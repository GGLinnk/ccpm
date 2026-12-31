<script lang="ts">
	import * as m from '#lib/paraglide/messages.js';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
</script>

<svelte:head>
	<title>{page.status} - ccpkg registry</title>
</svelte:head>

<div class="py-16 text-center">
	<p class="text-6xl font-bold text-stone-300 dark:text-stone-700">{page.status}</p>
	<p class="mt-3 text-stone-500 dark:text-stone-400">
		{page.error?.message ?? 'Something went wrong.'}
	</p>
	<a
		href={resolve('/')}
		class="mt-6 inline-block text-sm text-emerald-600 hover:underline dark:text-emerald-400"
	>
		{m.back_to_packages()}
	</a>
</div>
