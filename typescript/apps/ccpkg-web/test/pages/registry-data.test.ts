import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, spyOn, test, type Mock } from 'bun:test';
import messages from '../../messages/en.json';
import { startAppServer, type AppServer } from '../harness/app-server.js';
import { PAGE_LIMIT_MS, START_LIMIT_MS } from '../harness/limits.js';
import { record, startRegistryStub, type RegistryStub } from '../harness/registry-stub.js';
import { requestPage } from '../harness/request-page.js';

const SCRIPT_ADDRESS = 'javascript:alert(document.domain)';

/** What a registry may send and `ccpkg-server` does not. */
const FOREIGN = [
	{ name: 'foreign', origin: 'sideload' },
	{ name: 'hostile', origin: 'rebuild', source: { git: SCRIPT_ADDRESS } }
];

describe('pages of a registry sending what the frontend does not know', () => {
	let registry: RegistryStub;
	let app: AppServer;
	let warn: Mock<typeof console.warn>;

	beforeAll(async () => {
		registry = startRegistryStub();
		registry.packages.push(...FOREIGN);
		for (const { name, ...parts } of FOREIGN) registry.published.set(name, [record(name, parts)]);
		app = await startAppServer(registry.url);
	}, START_LIMIT_MS);

	beforeEach(() => {
		warn = spyOn(console, 'warn').mockImplementation(() => {});
	});

	afterEach(() => warn.mockRestore());

	afterAll(async () => {
		await app.close();
		await registry.stop();
	}, START_LIMIT_MS);

	test.each(['', 'package/foreign', 'package/hostile'])(
		'render /%s, without the script address',
		async (path) => {
			const { status, html } = await requestPage(app, path);
			expect(status).toBe(200);
			expect(html).not.toContain(SCRIPT_ADDRESS);
		},
		PAGE_LIMIT_MS
	);

	test(
		'list the package of an unknown origin with the others',
		async () => {
			const { html } = await requestPage(app, '');
			for (const name of ['foreign', 'hostile', 'bzip2', 'zlib']) {
				expect(html).toContain(`aria-label="${name}"`);
			}
			expect(html).not.toContain(messages.package_list_failed);
		},
		PAGE_LIMIT_MS
	);
});
