//! The background worker refreshing the mirror.

use std::fs;
use std::io::ErrorKind;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::error::{Error, Result};
use crate::mirror::{self, MirrorReport, MirrorSettings};
use crate::schedule::ManualOutcome;
use crate::schedule::constants::{
    AUTO_REFRESH_INTERVAL, LAST_RUN_FILE, MANUAL_REFRESH_COOLDOWN, RETRY_BACKOFF,
};
use crate::schedule::error::LastRunError;
use crate::storage::Storage;

/// A handle to the background mirror worker.
pub struct MirrorService {
    state: Arc<Mutex<MirrorState>>,
    trigger: Sender<()>,
    manual_enabled: bool,
}

/// The lock-guarded state shared between the worker and the request loop.
struct MirrorState {
    /// When the last refresh completed successfully.
    last_completed: Option<SystemTime>,
    /// When the last refresh was attempted, successful or not.
    last_attempt: Option<SystemTime>,
    /// When a manual refresh was last accepted.
    last_manual: Option<SystemTime>,
    /// Whether a refresh is running right now.
    running: bool,
}

impl MirrorService {
    /// Start the background worker and return a handle to it.
    ///
    /// The worker refreshes a week after the last recorded success (persisted
    /// across restarts in `mirror-last-run`), and immediately on the first run
    /// of a registry that has never mirrored.
    /// `settings` bounds each refresh.
    ///
    /// # Errors
    ///
    /// [`Error::MirrorWorker`] when the worker's thread cannot be started.
    pub fn start(
        storage: Storage,
        data: &Path,
        manual_enabled: bool,
        settings: MirrorSettings,
    ) -> Result<Self> {
        let scratch = data.join(mirror::SCRATCH_DIRECTORY);
        let state_file = data.join(LAST_RUN_FILE);
        let state = Arc::new(Mutex::new(MirrorState {
            last_completed: read_last_run(&state_file),
            last_attempt: None,
            last_manual: None,
            running: false,
        }));
        let (trigger, signals) = mpsc::channel();
        let worker_state = Arc::clone(&state);
        thread::Builder::new()
            .name("ccpkg-mirror".to_owned())
            .spawn(move || {
                let refresh = || mirror::mirror(&storage, &scratch, settings);
                worker(refresh, &state_file, &worker_state, &signals)
            })
            .map_err(Error::MirrorWorker)?;
        Ok(MirrorService {
            state,
            trigger,
            manual_enabled,
        })
    }

    /// Whether the manual-refresh endpoint is enabled.
    pub fn manual_enabled(&self) -> bool {
        self.manual_enabled
    }

    /// Request an immediate manual refresh, honoring the hourly cooldown.
    pub fn request_manual(&self) -> ManualOutcome {
        let now = SystemTime::now();
        let mut state = lock_state(&self.state);
        if state.running {
            return ManualOutcome::AlreadyRunning;
        }
        if let Some(last) = state.last_manual {
            let elapsed = now.duration_since(last).unwrap_or(Duration::ZERO);
            if elapsed < MANUAL_REFRESH_COOLDOWN {
                return ManualOutcome::TooSoon {
                    retry_after: MANUAL_REFRESH_COOLDOWN - elapsed,
                };
            }
        }
        // The worker drops its end of the channel only by stopping.
        if self.trigger.send(()).is_err() {
            return ManualOutcome::WorkerStopped;
        }
        state.last_manual = Some(now);
        ManualOutcome::Scheduled
    }
}

/// Lock the state shared with the worker.
///
/// Each field is assigned whole, so a thread that panicked leaves a usable state.
fn lock_state(state: &Mutex<MirrorState>) -> MutexGuard<'_, MirrorState> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Wait for the weekly deadline or a manual trigger, refresh, and repeat.
fn worker(
    refresh: impl Fn() -> Result<MirrorReport>,
    state_file: &Path,
    state: &Mutex<MirrorState>,
    signals: &mpsc::Receiver<()>,
) {
    loop {
        let wait = {
            let state = lock_state(state);
            next_wait(SystemTime::now(), state.last_completed, state.last_attempt)
        };
        let trigger = match signals.recv_timeout(wait) {
            Ok(()) => "manual",
            Err(RecvTimeoutError::Timeout) => "scheduled",
            Err(RecvTimeoutError::Disconnected) => return,
        };
        // Coalesce any triggers that piled up while waiting into this one run.
        while signals.try_recv().is_ok() {}
        run_once(&refresh, state_file, state, trigger);
    }
}

/// Run one refresh, recording the attempt, and the completion when nothing is left to retry.
///
/// A refresh that panics is one that failed: the worker serves the next one.
fn run_once(
    refresh: impl FnOnce() -> Result<MirrorReport>,
    state_file: &Path,
    state: &Mutex<MirrorState>,
    trigger: &str,
) {
    {
        let mut state = lock_state(state);
        state.running = true;
        state.last_attempt = Some(SystemTime::now());
    }
    let _span = tracing::info_span!("mirror_refresh", trigger).entered();
    tracing::info!("starting mirror refresh");
    // What a refresh shares with the next is on disk, where every write lands whole.
    let result = panic::catch_unwind(AssertUnwindSafe(refresh));
    let mut state = lock_state(state);
    state.running = false;
    match result {
        Ok(Ok(report)) => {
            tracing::info!(
                mirrored = report.mirrored,
                already_present = report.already_present,
                not_mirrored = report.failures.len(),
                "mirror refreshed",
            );
            if report.worth_retrying() {
                tracing::warn!("packages are missing, the next refresh comes early");
                return;
            }
            let now = SystemTime::now();
            state.last_completed = Some(now);
            if let Err(error) = write_last_run(state_file, now) {
                tracing::warn!(error = %error, "could not persist the mirror timestamp");
            }
        }
        Ok(Err(error)) => tracing::error!(error = ?error, "mirror refresh failed"),
        Err(_) => tracing::error!("mirror refresh panicked"),
    }
}

/// How long to wait before the next automatic refresh.
///
/// Zero when a refresh is due now (or has never run). After an attempt the
/// wait is floored at [`RETRY_BACKOFF`], so a run that keeps failing backs off
/// instead of spinning against the upstream repository.
fn next_wait(
    now: SystemTime,
    last_completed: Option<SystemTime>,
    last_attempt: Option<SystemTime>,
) -> Duration {
    let since = |earlier: SystemTime| now.duration_since(earlier).unwrap_or(Duration::ZERO);
    let weekly = match last_completed {
        None => Duration::ZERO,
        Some(completed) => AUTO_REFRESH_INTERVAL.saturating_sub(since(completed)),
    };
    let retry_floor = match last_attempt {
        None => Duration::ZERO,
        Some(attempt) => RETRY_BACKOFF.saturating_sub(since(attempt)),
    };
    weekly.max(retry_floor)
}

/// Read the persisted last-success timestamp, if any.
///
/// A record that cannot be read is reported and counts as none, so the mirror runs again.
fn read_last_run(path: &Path) -> Option<SystemTime> {
    load_last_run(path).unwrap_or_else(|error| {
        tracing::warn!(
            error = ?error,
            path = %path.display(),
            "unreadable mirror timestamp, mirroring as if never done",
        );
        None
    })
}

/// The persisted last-success timestamp, `None` when none was ever written.
fn load_last_run(path: &Path) -> core::result::Result<Option<SystemTime>, LastRunError> {
    let record = match fs::read_to_string(path) {
        Ok(record) => record,
        Err(source) if source.kind() == ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(LastRunError::Read(source)),
    };
    let seconds: u64 = record.trim().parse().map_err(LastRunError::NotSeconds)?;
    UNIX_EPOCH
        .checked_add(Duration::from_secs(seconds))
        .map(Some)
        .ok_or(LastRunError::OutOfRange { seconds })
}

/// Persist the last-success timestamp as unix epoch seconds.
fn write_last_run(path: &Path, time: SystemTime) -> std::io::Result<()> {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs();
    let temp = path.with_extension("tmp");
    fs::write(&temp, seconds.to_string())?;
    fs::rename(&temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mirror::{PackageError, PackageFailure};

    #[test]
    fn a_never_mirrored_registry_refreshes_immediately() {
        assert_eq!(next_wait(SystemTime::now(), None, None), Duration::ZERO);
    }

    #[test]
    fn a_recent_success_waits_about_a_week() {
        let now = SystemTime::now();
        let completed = now - Duration::from_secs(60);
        let wait = next_wait(now, Some(completed), Some(completed));
        assert!(wait > AUTO_REFRESH_INTERVAL - Duration::from_secs(120));
        assert!(wait <= AUTO_REFRESH_INTERVAL);
    }

    #[test]
    fn an_overdue_success_refreshes_immediately() {
        let now = SystemTime::now();
        let completed = now - (AUTO_REFRESH_INTERVAL + Duration::from_secs(60));
        assert_eq!(
            next_wait(now, Some(completed), Some(completed)),
            Duration::ZERO,
        );
    }

    #[test]
    fn a_failed_attempt_backs_off_before_retrying() {
        let now = SystemTime::now();
        let attempt = now - Duration::from_secs(60);
        // Never completed, only attempted: the weekly term is zero, so the
        // retry floor is what keeps the worker from spinning.
        let wait = next_wait(now, None, Some(attempt));
        assert!(wait > Duration::ZERO);
        assert!(wait <= RETRY_BACKOFF);
    }

    /// A state in which nothing ever ran.
    fn idle() -> Mutex<MirrorState> {
        Mutex::new(MirrorState {
            last_completed: None,
            last_attempt: None,
            last_manual: None,
            running: false,
        })
    }

    #[test]
    fn a_refresh_that_panics_leaves_the_next_one_possible() {
        let temp = tempfile::TempDir::new().unwrap();
        let record = temp.path().join(LAST_RUN_FILE);
        let state = idle();

        run_once(
            || panic!("a refresh failing where it cannot go on"),
            &record,
            &state,
            "manual",
        );

        let state = state.lock().unwrap();
        assert!(!state.running);
        assert_eq!(state.last_completed, None);
        assert!(!record.exists());
    }

    #[test]
    fn a_refresh_is_complete_only_when_nothing_is_left_to_retry() {
        let temp = tempfile::TempDir::new().unwrap();
        let record = temp.path().join(LAST_RUN_FILE);
        let missing = |cause| MirrorReport {
            failures: vec![PackageFailure {
                package: "a".to_owned(),
                version: "1".to_owned(),
                cause,
            }],
            ..MirrorReport::default()
        };
        let transient = PackageError::Download(ccpm_pacman::Error::NoRepositoriesConfigured);
        let lasting = PackageError::NameTaken {
            existing: "A".to_owned(),
        };

        let state = idle();
        run_once(|| Ok(missing(transient)), &record, &state, "manual");
        assert!(!record.exists());
        assert!(!state.lock().unwrap().running);

        run_once(|| Ok(missing(lasting)), &record, &state, "manual");
        assert!(record.exists());
        assert!(state.lock().unwrap().last_completed.is_some());
    }

    #[test]
    fn a_manual_refresh_without_a_worker_is_not_reported_as_scheduled() {
        let (trigger, signals) = mpsc::channel();
        drop(signals);
        let service = MirrorService {
            state: Arc::new(Mutex::new(MirrorState {
                last_completed: None,
                last_attempt: None,
                last_manual: None,
                running: false,
            })),
            trigger,
            manual_enabled: true,
        };

        assert!(!matches!(
            service.request_manual(),
            ManualOutcome::Scheduled
        ));
    }

    #[test]
    fn a_record_never_written_is_no_failure() {
        let temp = tempfile::TempDir::new().unwrap();

        let loaded = load_last_run(&temp.path().join("mirror-last-run"));

        assert!(matches!(loaded, Ok(None)), "{loaded:?}");
    }

    #[test]
    fn each_unusable_record_has_its_own_failure() {
        let temp = tempfile::TempDir::new().unwrap();
        let path = temp.path().join("mirror-last-run");
        let load = |record: &str| {
            fs::write(&path, record).unwrap();
            load_last_run(&path)
        };

        assert!(matches!(
            load("yesterday"),
            Err(LastRunError::NotSeconds(_))
        ));
        assert!(matches!(
            load(&u64::MAX.to_string()),
            Err(LastRunError::OutOfRange { seconds: u64::MAX }),
        ));
        // A directory is there, and cannot be read as a file.
        assert!(matches!(
            load_last_run(temp.path()),
            Err(LastRunError::Read(_)),
        ));
    }

    #[test]
    fn a_state_left_by_a_panic_still_takes_a_manual_refresh() {
        let (trigger, _signals) = mpsc::channel();
        let service = MirrorService {
            state: Arc::new(Mutex::new(MirrorState {
                last_completed: None,
                last_attempt: None,
                last_manual: None,
                running: false,
            })),
            trigger,
            manual_enabled: true,
        };
        let state = Arc::clone(&service.state);
        let panicked = thread::spawn(move || {
            let _guard = state.lock().unwrap();
            panic!("a thread failing while it holds the state");
        })
        .join();
        assert!(panicked.is_err());

        assert!(matches!(service.request_manual(), ManualOutcome::Scheduled));
    }

    #[test]
    fn persisted_timestamp_round_trips() {
        let temp = tempfile::TempDir::new().unwrap();
        let path = temp.path().join("mirror-last-run");
        let when = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        write_last_run(&path, when).unwrap();
        assert_eq!(read_last_run(&path), Some(when));
    }
}
