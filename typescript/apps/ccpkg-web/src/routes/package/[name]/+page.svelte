<script lang="ts">
	import * as m from '#lib/paraglide/messages.js';
	import { resolve } from '$app/paths';
	import { Icon } from '@steeze-ui/svelte-icon';
	import { ArrowLeft } from '@steeze-ui/heroicons';
	import OriginBadge from '#lib/components/OriginBadge.svelte';

	let { data } = $props();

	const latest = $derived(data.records.find((record) => !record.yanked) ?? data.records[0]);
</script>

<svelte:head>
	<title>{data.name} - ccpkg registry</title>
</svelte:head>

<a
	href={resolve('/')}
	class="inline-flex items-center gap-1 text-sm text-stone-500 hover:text-stone-900 dark:hover:text-stone-100"
>
	<Icon src={ArrowLeft} class="h-4 w-4 rtl:rotate-180" />
	{m.all_packages()}
</a>

<header class="mt-3 flex flex-wrap items-baseline gap-x-3 gap-y-1">
	<h1 class="text-3xl font-bold tracking-tight">{data.name}</h1>
	<span class="font-mono text-lg text-emerald-600 dark:text-emerald-400">{latest.vers}</span>
	{#if latest.yanked}
		<span
			class="rounded bg-amber-100 px-2 py-0.5 text-xs font-medium text-amber-800 dark:bg-amber-950 dark:text-amber-300"
		>
			{m.yanked()}
		</span>
	{/if}
</header>

<div
	class="mt-5 rounded-lg border border-stone-800 bg-stone-900 px-4 py-3 font-mono text-sm text-stone-100"
>
	<span class="select-none text-stone-500" dir="ltr">$ </span>ccpm add {data.name}@{latest.vers}
</div>

<div class="mt-8 grid gap-8 lg:grid-cols-3">
	<div class="lg:col-span-2">
		<h2 class="text-lg font-semibold">{m.versions()}</h2>
		<ul
			class="mt-3 divide-y divide-stone-200 overflow-hidden rounded-lg border border-stone-200 bg-white dark:divide-stone-800 dark:border-stone-800 dark:bg-stone-900"
		>
			<!-- Keyed by the entry itself: a registry may repeat a version. -->
			{#each data.records as record (record)}
				<li class="px-4 py-3">
					<div class="flex items-center justify-between gap-3">
						<span class="font-mono text-sm font-medium">{record.vers}</span>
						<div class="flex items-center gap-2">
							{#if record.origin}
								<OriginBadge origin={record.origin} source={record.source} size="sm" />
							{/if}
							{#if record.yanked}
								<span
									class="rounded bg-amber-100 px-2 py-0.5 text-xs text-amber-800 dark:bg-amber-950 dark:text-amber-300"
								>
									{m.yanked()}
								</span>
							{/if}
						</div>
					</div>
					{#if record.deps.length > 0}
						<ul class="mt-2 space-y-0.5">
							<!-- Keyed by the entry itself: a record may name a dependency twice. -->
							{#each record.deps as dependency (dependency)}
								<li class="text-xs text-stone-600 dark:text-stone-400">
									<a
										href={resolve('/package/[name]', { name: dependency.name })}
										class="text-emerald-700 hover:underline dark:text-emerald-400"
									>
										{dependency.name}
									</a>
									<span class="font-mono">{dependency.req}</span>
								</li>
							{/each}
						</ul>
					{:else}
						<p class="mt-2 text-xs text-stone-400 dark:text-stone-600">{m.no_dependencies()}</p>
					{/if}
					<p class="mt-2 truncate font-mono text-xs text-stone-400 dark:text-stone-600">
						sha256: {record.cksum}
					</p>
				</li>
			{/each}
		</ul>
	</div>

	<aside class="text-sm">
		<div
			class="rounded-lg border border-stone-200 bg-white p-4 dark:border-stone-800 dark:bg-stone-900"
		>
			<h3 class="font-semibold">{m.metadata()}</h3>
			<dl class="mt-2 space-y-1.5 text-stone-600 dark:text-stone-400">
				<div class="flex justify-between gap-4">
					<dt>{m.latest()}</dt>
					<dd class="font-mono">{latest.vers}</dd>
				</div>
				<div class="flex justify-between gap-4">
					<dt>{m.versions()}</dt>
					<dd>{data.records.length}</dd>
				</div>
				<div class="flex justify-between gap-4">
					<dt>{m.dependencies()}</dt>
					<dd>{latest.deps.length}</dd>
				</div>
				{#if latest.origin}
					<div class="flex items-center justify-between gap-4">
						<dt>{m.origin_label()}</dt>
						<dd>
							<OriginBadge origin={latest.origin} source={latest.source} size="md" />
						</dd>
					</div>
				{/if}
				{#if latest.links}
					<div class="flex justify-between gap-4">
						<dt>{m.links_field()}</dt>
						<dd class="truncate font-mono">{latest.links}</dd>
					</div>
				{/if}
			</dl>
		</div>
	</aside>
</div>
