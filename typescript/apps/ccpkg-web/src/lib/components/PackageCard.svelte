<script lang="ts">
	import { resolve } from '$app/paths';
	import { Icon } from '@steeze-ui/svelte-icon';
	import { CubeTransparent, ChevronRight } from '@steeze-ui/heroicons';
	import OriginBadge from './OriginBadge.svelte';
	import type { PackageSummary } from '#lib/registry/model/package-summary.js';

	let { pkg }: { pkg: PackageSummary } = $props();
</script>

<li
	class="group relative flex items-center gap-3 px-4 py-3 transition hover:bg-stone-50 dark:hover:bg-stone-800/50"
>
	<!-- Laid over the whole card, so the badge's own link is its sibling and never its descendant. -->
	<a
		href={resolve('/package/[name]', { name: pkg.name })}
		aria-label={pkg.name}
		class="absolute inset-0 z-1"
	></a>
	<Icon
		src={CubeTransparent}
		class="h-5 w-5 shrink-0 text-stone-400 transition group-hover:text-emerald-500"
	/>
	<span class="min-w-0 flex-1 truncate font-medium text-stone-800 dark:text-stone-100">
		{pkg.name}
	</span>
	{#if pkg.origin}
		<OriginBadge origin={pkg.origin} source={pkg.source} size="sm" />
	{/if}
	<Icon
		src={ChevronRight}
		class="h-4 w-4 shrink-0 text-stone-300 transition group-hover:text-emerald-500 rtl:rotate-180 dark:text-stone-600"
	/>
</li>
