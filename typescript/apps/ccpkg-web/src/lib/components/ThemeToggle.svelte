<script lang="ts">
	import * as m from '#lib/paraglide/messages.js';
	import { Icon } from '@steeze-ui/svelte-icon';
	import { Sun, Moon } from '@steeze-ui/heroicons';

	// Seeded by the inline script in app.html; undefined during SSR.
	const isDark = (): boolean =>
		typeof document !== 'undefined' &&
		document.documentElement.classList.contains('dark');

	let dark = $state(isDark());

	const toggle = () => {
		dark = !dark;
		document.documentElement.classList.toggle('dark', dark);
		localStorage.setItem('theme', dark ? 'dark' : 'light');
	};
</script>

<button
	type="button"
	onclick={toggle}
	aria-label={m.toggle_theme()}
	class="rounded-md p-2 text-stone-500 transition hover:bg-stone-100 hover:text-stone-900 dark:text-stone-400 dark:hover:bg-stone-800 dark:hover:text-stone-100"
>
	<Icon src={dark ? Sun : Moon} class="h-5 w-5" />
</button>
