<script lang="ts">
	import * as m from '#lib/paraglide/messages.js';
	import { Icon } from '@steeze-ui/svelte-icon';
	import { SignalSlash } from '@steeze-ui/heroicons';
</script>

<div
	class="flex items-center justify-center gap-2 bg-amber-500 px-4 py-2 text-center text-sm font-medium text-white"
>
	<Icon src={SignalSlash} class="h-4 w-4 shrink-0" />
	<span>{m.registry_offline()}</span>
</div>
