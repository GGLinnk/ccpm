<script lang="ts">
	import * as m from '#lib/paraglide/messages.js';
	import { Icon } from '@steeze-ui/svelte-icon';
	import { SignalSlash } from '@steeze-ui/heroicons';
	import LanguageSwitcher from '#lib/components/LanguageSwitcher.svelte';
	import ThemeToggle from '#lib/components/ThemeToggle.svelte';

	// Retry backoff: 10 probes 5s apart, then 5 at 10s, 2 at 20s, then 60s forever.
	const SCHEDULE: { interval: number; count: number }[] = [
		{ interval: 5, count: 10 },
		{ interval: 10, count: 5 },
		{ interval: 20, count: 2 },
		{ interval: 60, count: Infinity }
	];

	/** Seconds to wait before the probe numbered `attempt` (zero-based). */
	const intervalFor = (attempt: number): number => {
		let remaining = attempt;
		for (const phase of SCHEDULE) {
			if (remaining < phase.count) return phase.interval;
			remaining -= phase.count;
		}
		return SCHEDULE[SCHEDULE.length - 1].interval;
	};

	let attempts = 0;
	let seconds = $state(intervalFor(0));
	let checking = $state(false);

	// Count down each second; on zero, probe the same-origin health route and
	// reload once the server is back, then wait the next scheduled interval.
	$effect(() => {
		const tick = async () => {
			if (checking) return;
			seconds -= 1;
			if (seconds > 0) return;
			checking = true;
			try {
				const res = await fetch('/api/health');
				if (res.ok && (await res.json()).online === true) {
					location.reload();
					return;
				}
			} catch {
				/* still offline */
			}
			attempts += 1;
			checking = false;
			seconds = intervalFor(attempts);
		};
		const id = setInterval(tick, 1000);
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
		<span>
			{checking ? m.offline_checking() : m.offline_next_attempt({ seconds })}
		</span>
	</div>
</div>
