//! Periodic and on-demand mirror refresh.
//!
//! A background worker thread refreshes the devkitPro mirror automatically
//! once a week, and -- when manual mode is enabled -- on demand at most once
//! an hour. Both paths funnel through the single worker thread, so a refresh
//! never runs twice at once; index writes are additionally serialized by the
//! storage write lock, so a refresh and an HTTP publish never corrupt the
//! index.

mod error;

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ccpm_http::ByteLimit;

use crate::error::{Error, Result};
use crate::mirror;
use crate::schedule::error::LastRunError;
use crate::storage::Storage;

/// Automatic mirror refresh cadence: once a week.
const AUTO_REFRESH_INTERVAL: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Minimum spacing between accepted manual refreshes: once an hour.
const MANUAL_REFRESH_COOLDOWN: Duration = Duration::from_secs(60 * 60);

/// After a failed refresh, wait at least this long before retrying, so a
/// persistent upstream failure cannot busy-loop the worker.
const RETRY_BACKOFF: Duration = Duration::from_secs(60 * 60);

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

/// The outcome of a manual-refresh request.
pub enum ManualOutcome {
    /// A refresh was scheduled.
    Scheduled,
    /// A refresh is already running.
    AlreadyRunning,
    /// The worker has stopped, so no refresh will run.
    WorkerStopped,
    /// The hourly cooldown has not elapsed yet.
    TooSoon {
        /// How long until a manual refresh is allowed again.
        retry_after: Duration,
    },
}

impl MirrorService {
    /// Start the background worker and return a handle to it.
    ///
    /// The worker refreshes a week after the last recorded success (persisted
    /// across restarts in `mirror-last-run`), and immediately on the first run
    /// of a registry that has never mirrored.
    /// `decompressed_limit` bounds what each refresh decompresses.
    ///
    /// # Errors
    ///
    /// [`Error::MirrorWorker`] when the worker's thread cannot be started.
    pub fn start(
        storage: Storage,
        data: &Path,
        manual_enabled: bool,
        decompressed_limit: ByteLimit,
    ) -> Result<Self> {
        let scratch = data.join(".mirror-scratch");
        let state_file = data.join("mirror-last-run");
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
                worker(
                    storage,
                    scratch,
                    state_file,
                    decompressed_limit,
                    worker_state,
                    signals,
                )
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
    storage: Storage,
    scratch: PathBuf,
    state_file: PathBuf,
    decompressed_limit: ByteLimit,
    state: Arc<Mutex<MirrorState>>,
    signals: mpsc::Receiver<()>,
) {
    loop {
        let wait = {
            let state = lock_state(&state);
            next_wait(SystemTime::now(), state.last_completed, state.last_attempt)
        };
        let trigger = match signals.recv_timeout(wait) {
            Ok(()) => "manual",
            Err(RecvTimeoutError::Timeout) => "scheduled",
            Err(RecvTimeoutError::Disconnected) => return,
        };
        // Coalesce any triggers that piled up while waiting into this one run.
        while signals.try_recv().is_ok() {}
        run_once(
            &storage,
            &scratch,
            &state_file,
            decompressed_limit,
            &state,
            trigger,
        );
    }
}

/// Run one refresh, recording the attempt, and the completion when it succeeds.
fn run_once(
    storage: &Storage,
    scratch: &Path,
    state_file: &Path,
    decompressed_limit: ByteLimit,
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
    let result = mirror::mirror(storage, scratch, decompressed_limit);
    let mut state = lock_state(state);
    state.running = false;
    match result {
        Ok(report) => {
            let now = SystemTime::now();
            state.last_completed = Some(now);
            if let Err(error) = write_last_run(state_file, now) {
                tracing::warn!(error = %error, "could not persist the mirror timestamp");
            }
            tracing::info!(
                mirrored = report.mirrored,
                already_present = report.already_present,
                "mirror refreshed",
            );
        }
        Err(error) => tracing::error!(error = ?error, "mirror refresh failed"),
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
