<script lang="ts">
	import '../app.css';
	import * as m from '#lib/paraglide/messages.js';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { Icon } from '@steeze-ui/svelte-icon';
	import { MagnifyingGlass } from '@steeze-ui/heroicons';
	import { search } from '#lib/search.svelte.js';
	import LanguageSwitcher from '#lib/components/LanguageSwitcher.svelte';
	import OfflineBanner from '#lib/components/OfflineBanner.svelte';
	import OfflineScreen from '#lib/components/OfflineScreen.svelte';
	import ThemeToggle from '#lib/components/ThemeToggle.svelte';

	let { data, children } = $props();

	/** Delay between two liveness probes of an open page. */
	const PROBE_INTERVAL_MS = 20_000;

	// The page loaded online: a background probe raises the banner if the registry drops.
	let online = $state(true);

	$effect(() => {
		const id = setInterval(async () => {
			try {
				const res = await fetch('/api/health');
				online = res.ok && (await res.json()).online === true;
			} catch {
				online = false;
			}
		}, PROBE_INTERVAL_MS);
		return () => clearInterval(id);
	});

	const submitSearch = (event: SubmitEvent) => {
		event.preventDefault();
		goto(resolve('/'));
	};
</script>

{#if !data.serverOnline}
	<OfflineScreen />
{:else}
	<div
		class="flex min-h-screen flex-col bg-stone-50 text-stone-900 dark:bg-stone-950 dark:text-stone-100"
	>
		<header
			class="sticky top-0 z-10 border-b border-stone-200 bg-white/90 backdrop-blur dark:border-stone-800 dark:bg-stone-900/90"
		>
			<div class="mx-auto flex max-w-5xl items-center gap-4 px-6 py-3">
				<a
					href={data.canonicalUrl}
					class="flex shrink-0 items-center gap-2 text-lg font-semibold tracking-tight"
				>
					<img src="/favicon.svg" alt="ccpm" class="h-7 w-7" />
					<span class="hidden text-emerald-600 sm:inline dark:text-emerald-400">pkg</span>
				</a>

				<form class="relative min-w-0 flex-1" onsubmit={submitSearch}>
					<Icon
						src={MagnifyingGlass}
						class="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-stone-400"
					/>
					<input
						type="search"
						placeholder={m.search_placeholder()}
						bind:value={search.query}
						class="w-full rounded-md border border-stone-300 bg-stone-50 py-1.5 pr-3 pl-9 text-sm focus:border-emerald-500 focus:bg-white focus:ring-1 focus:ring-emerald-500 focus:outline-none dark:border-stone-700 dark:bg-stone-800 dark:focus:bg-stone-900"
					/>
				</form>

				<div class="flex shrink-0 items-center gap-2">
					<LanguageSwitcher />
					<ThemeToggle />
				</div>
			</div>

			{#if !online}
				<!-- Overlaid under the header, so the page keeps its layout when it appears. -->
				<div class="absolute inset-x-0 top-full">
					<OfflineBanner />
				</div>
			{/if}
		</header>

		<main class="mx-auto w-full max-w-5xl flex-1 px-6 py-10">
			{@render children?.()}
		</main>

		<footer
			class="border-t border-stone-200 py-6 text-center text-sm text-stone-400 dark:border-stone-800 dark:text-stone-600"
		>
			{m.footer()}
		</footer>
	</div>
{/if}
