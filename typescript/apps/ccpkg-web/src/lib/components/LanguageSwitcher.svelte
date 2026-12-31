<script lang="ts">
	import * as m from '#lib/paraglide/messages.js';
	import { locales, getLocale, setLocale, isLocale } from '#lib/paraglide/runtime.js';

	const names: Record<string, string> = {
		en: 'English',
		fr: 'Français',
		es: 'Español',
		zh: '中文',
		hi: 'हिन्दी',
		ar: 'العربية',
		ru: 'Русский'
	};

	const change = (event: Event) => {
		const value = (event.currentTarget as HTMLSelectElement).value;
		if (isLocale(value)) setLocale(value);
	};
</script>

<label class="sr-only" for="locale-select">{m.language()}</label>
<select
	id="locale-select"
	value={getLocale()}
	onchange={change}
	class="rounded-md border border-stone-300 bg-white px-2 py-1.5 text-sm text-stone-700 hover:border-stone-400 focus:border-emerald-500 focus:outline-none dark:border-stone-700 dark:bg-stone-900 dark:text-stone-200"
>
	{#each locales as locale (locale)}
		<option value={locale}>{names[locale] ?? locale}</option>
	{/each}
</select>
