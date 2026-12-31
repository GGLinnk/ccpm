<script lang="ts">
	import * as m from '#lib/paraglide/messages.js';
	import { Icon } from '@steeze-ui/svelte-icon';
	import { ArchiveBox, ArrowPath, ShieldCheck } from '@steeze-ui/heroicons';
	import type { Origin } from '#lib/registry/model/origin.js';
	import type { OriginSource } from '#lib/registry/model/origin-source.js';

	let {
		origin,
		source,
		size = 'sm'
	}: {
		origin: Origin;
		source?: OriginSource;
		size?: 'sm' | 'md';
	} = $props();

	const variants = {
		archive: {
			icon: ArchiveBox,
			label: () => m.origin_archive(),
			classes: 'bg-blue-100 text-blue-800 dark:bg-blue-950 dark:text-blue-300'
		},
		rebuild: {
			icon: ArrowPath,
			label: () => m.origin_rebuild(),
			classes: 'bg-amber-100 text-amber-800 dark:bg-amber-950 dark:text-amber-300'
		},
		manifest: {
			icon: ShieldCheck,
			label: () => m.origin_manifest(),
			classes: 'bg-emerald-100 text-emerald-800 dark:bg-emerald-950 dark:text-emerald-300'
		}
	} as const;

	const variant = $derived(variants[origin]);
	const label = $derived(variant.label());
	const sizing = $derived(
		size === 'md'
			? 'gap-1.5 px-2.5 py-1 text-sm'
			: 'gap-1 px-2 py-0.5 text-xs'
	);
	const iconSize = $derived(size === 'md' ? 'h-4 w-4' : 'h-3.5 w-3.5');
	const gitHref = $derived(origin === 'rebuild' ? source?.git : undefined);
</script>

{#if gitHref}
	<!-- Raised in the stacking order, so the link stays clickable over an overlay of its container. -->
	<a
		href={gitHref}
		target="_blank"
		rel="noopener noreferrer"
		aria-label={m.origin_git_tooltip()}
		title={m.origin_git_tooltip()}
		class="relative z-2 inline-flex items-center rounded font-medium transition hover:underline {sizing} {variant.classes}"
	>
		<Icon src={variant.icon} class={iconSize} />
		<span>{label}</span>
	</a>
{:else}
	<span
		aria-label={label}
		class="inline-flex items-center rounded font-medium {sizing} {variant.classes}"
	>
		<Icon src={variant.icon} class={iconSize} />
		<span>{label}</span>
	</span>
{/if}
