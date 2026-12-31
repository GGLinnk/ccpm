<script lang="ts">
	import * as m from '#lib/paraglide/messages.js';
	import { Icon } from '@steeze-ui/svelte-icon';
	import { SignalSlash } from '@steeze-ui/heroicons';
	import LanguageSwitcher from '#lib/components/LanguageSwitcher.svelte';
	import ThemeToggle from '#lib/components/ThemeToggle.svelte';
	import { probeRegistry } from '#lib/registry/probe.js';

	// Retry backoff: each phase waits longer between probes, and the last one never ends.
	const SCHEDULE: { waitSeconds: number; probes: number }[] = [
		{ waitSeconds: 5, probes: 10 },
		{ waitSeconds: 10, probes: 5 },
		{ waitSeconds: 20, probes: 2 },
		{ waitSeconds: 60, probes: Infinity }
	];

	const COUNTDOWN_STEP_MS = 1000;
	const LONGEST_WAIT_SECONDS = Math.max(...SCHEDULE.map((phase) => phase.waitSeconds));

	/** Seconds to wait before the probe numbered `attempt` (zero-based). */
	const intervalFor = (attempt: number): number => {
		let remaining = attempt;
		for (const phase of SCHEDULE) {
			if (remaining < phase.probes) return phase.waitSeconds;
			remaining -= phase.probes;
		}
		return SCHEDULE[SCHEDULE.length - 1].waitSeconds;
	};

	let attempts = 0;
	let seconds = $state(intervalFor(0));
	let checking = $state(false);

	// Counts down, probes the registry at zero and reloads once it answers.
	// A failed probe starts the next scheduled wait.
	$effect(() => {
		const tick = async () => {
			if (checking) return;
			seconds -= 1;
			if (seconds > 0) return;
			checking = true;
			if (await probeRegistry()) {
				location.reload();
				return;
			}
			attempts += 1;
			checking = false;
			seconds = intervalFor(attempts);
		};
		const id = setInterval(tick, COUNTDOWN_STEP_MS);
		return () => clearInterval(id);
	});
</script>

<div class="flex min-h-screen flex-col bg-stone-50 dark:bg-stone-950">
	<div class="flex items-center justify-between p-4">
		<div class="flex items-center gap-2 text-lg font-semibold tracking-tight">
			<img src="/favicon.svg" alt="ccpm" class="h-7 w-7" />
			<span class="hidden text-emerald-600 sm:inline dark:text-emerald-400">pkg</span>
		</div>
		<div class="flex items-center gap-2">
			<LanguageSwitcher />
			<ThemeToggle />
		</div>
	</div>

	<div class="flex flex-1 flex-col items-center justify-center gap-4 px-6 text-center">
		<Icon src={SignalSlash} class="h-16 w-16 text-amber-500" />
		<h1 class="text-2xl font-bold text-stone-900 dark:text-stone-100">{m.registry_offline()}</h1>
		<p class="max-w-sm text-sm text-stone-500 dark:text-stone-400">{m.offline_auto_retry()}</p>
	</div>

	<div
		class="flex items-center justify-center gap-2 p-4 text-xs text-stone-400 dark:text-stone-600"
	>
		<span class="h-1.5 w-1.5 animate-pulse rounded-full bg-amber-500"></span>
		<!-- The unseen texts hold the width of the widest state, so the line stays put as its text changes. -->
		<span class="grid tabular-nums *:col-start-1 *:row-start-1">
			<span class="invisible" aria-hidden="true">{m.offline_checking()}</span>
			<span class="invisible" aria-hidden="true">
				{m.offline_next_attempt({ seconds: LONGEST_WAIT_SECONDS })}
			</span>
			<span>{checking ? m.offline_checking() : m.offline_next_attempt({ seconds })}</span>
		</span>
	</div>
</div>
