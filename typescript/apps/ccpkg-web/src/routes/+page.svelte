<script lang="ts">
	import * as m from '#lib/paraglide/messages.js';
	import { search } from '#lib/search.svelte.js';
	import PackageCard from '#lib/components/PackageCard.svelte';

	let { data } = $props();

	let shown = $derived(
		data.packages.filter((pkg) => pkg.name.toLowerCase().includes(search.query.toLowerCase()))
	);
</script>

<svelte:head>
	<title>ccpkg registry</title>
</svelte:head>

<section class="text-center">
	<h1 class="text-3xl font-bold tracking-tight sm:text-4xl">{m.home_heading()}</h1>
	<p class="mx-auto mt-3 max-w-2xl text-stone-500 dark:text-stone-400">{m.tagline()}</p>
	<p
		class="mt-5 inline-block rounded-full bg-emerald-50 px-3 py-1 text-sm font-medium text-emerald-700 dark:bg-emerald-950 dark:text-emerald-300"
	>
		{m.package_count({ count: data.packages.length })}
	</p>
</section>

{#if data.listFailed}
	<p
		class="mt-10 rounded-lg bg-red-50 px-4 py-3 text-sm text-red-700 dark:bg-red-950 dark:text-red-300"
	>
		{m.package_list_failed()}
	</p>
{:else if shown.length === 0}
	<p class="mt-10 text-center text-sm text-stone-500">{m.no_results()}</p>
{:else}
	<ul
		class="mt-8 divide-y divide-stone-200 overflow-hidden rounded-lg border border-stone-200 bg-white dark:divide-stone-800 dark:border-stone-800 dark:bg-stone-900"
	>
		<!-- Keyed by the entry itself: a registry may list a name twice. -->
		{#each shown as pkg (pkg)}
			<PackageCard {pkg} />
		{/each}
	</ul>
{/if}
