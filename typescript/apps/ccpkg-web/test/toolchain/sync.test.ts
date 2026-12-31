import { expect, test } from 'bun:test';
import { fileURLToPath } from 'node:url';

const APPLICATION_DIRECTORY = fileURLToPath(new URL('../..', import.meta.url));
/** Time allowed to one cold run of SvelteKit's type generation. */
const SYNC_LIMIT_MS = 120_000;

// `check`, `build` and the page tests all start with this step, which reads the TypeScript configuration.
test(
	'SvelteKit writes its types under the runtime of the scripts',
	async () => {
		const sync = Bun.spawn([process.execPath, '--bun', 'run', 'svelte-kit', 'sync'], {
			cwd: APPLICATION_DIRECTORY,
			stdout: 'ignore',
			stderr: 'pipe'
		});
		const [errors, status] = await Promise.all([new Response(sync.stderr).text(), sync.exited]);
		expect(status, errors).toBe(0);
	},
	SYNC_LIMIT_MS
);
