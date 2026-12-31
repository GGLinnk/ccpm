import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, spyOn, test, type Mock } from 'bun:test';
import messages from '../../messages/en.json';
import { startAppServer, type AppServer } from '../harness/app-server.js';
import { PAGE_LIMIT_MS, START_LIMIT_MS } from '../harness/limits.js';
import { startRegistryStub, type RegistryStub } from '../harness/registry-stub.js';
import { requestPage } from '../harness/request-page.js';

describe('pages of a registry that stops answering', () => {
	const LIMIT_MS = 200;
	/** Long enough for the limit to have run out, short enough to fail within the test. */
	const STILL_WAITING_MS = 10_000;
	let registry: RegistryStub;
	let app: AppServer;
	let error: Mock<typeof console.error>;

	const answered = (path: string) =>
		Promise.race([
			requestPage(app, path),
			Bun.sleep(STILL_WAITING_MS).then(() => ({ status: 0, html: 'no answer' }))
		]);

	beforeAll(async () => {
		process.env.CCPKG_REQUEST_TIMEOUT_MS = String(LIMIT_MS);
		registry = startRegistryStub();
		app = await startAppServer(registry.url);
		await requestPage(app, '');
		registry.list = 'silent';
		registry.records = 'silent';
	}, START_LIMIT_MS);

	beforeEach(() => {
		error = spyOn(console, 'error').mockImplementation(() => {});
	});

	afterEach(() => error.mockRestore());

	afterAll(async () => {
		delete process.env.CCPKG_REQUEST_TIMEOUT_MS;
		await registry.stop();
		await app.close();
	}, START_LIMIT_MS);

	test(
		'say that the package list failed',
		async () => {
			const { status, html } = await answered('');
			expect(status).toBe(200);
			expect(html).toContain(messages.package_list_failed);
		},
		PAGE_LIMIT_MS
	);

	test(
		'answer the page of a package with an error, which the server logs',
		async () => {
			const { status } = await answered('package/zlib');
			expect(status).toBe(500);
			expect(error.mock.calls.map((call) => Bun.inspect(call)).join('\n')).toContain(
				'RegistryTimeoutError'
			);
		},
		PAGE_LIMIT_MS
	);
});
