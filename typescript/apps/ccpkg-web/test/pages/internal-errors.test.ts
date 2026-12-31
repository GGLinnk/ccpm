import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, test } from 'bun:test';
import messages from '../../messages/en.json';
import { startAppServer, type AppServer } from '../harness/app-server.js';
import { recordErrorLog, type ErrorLog } from '../harness/error-log.js';
import { PAGE_LIMIT_MS, START_LIMIT_MS } from '../harness/limits.js';
import { startRegistryStub, type RegistryStub } from '../harness/registry-stub.js';
import { requestPage } from '../harness/request-page.js';

const CONNECTION_ERROR = /ECONNREFUSED|ConnectionRefused|Unable to connect/;

describe('a package list the registry cannot give', () => {
	let registry: RegistryStub;
	let app: AppServer;
	let log: ErrorLog;

	beforeAll(async () => {
		registry = startRegistryStub();
		app = await startAppServer(registry.url);
		await requestPage(app, '');
	}, START_LIMIT_MS);

	beforeEach(() => {
		log = recordErrorLog();
	});

	afterEach(() => log.restore());

	afterAll(async () => {
		await app.close();
		await registry.stop();
	}, START_LIMIT_MS);

	test.each([
		{ answer: 'status' as const, detail: '500', leaks: ['responded', 'answered', '/api/v1/'] },
		{ answer: 'garbled' as const, detail: 'JSON', leaks: ['JSON', 'SyntaxError', '/api/v1/'] }
	])(
		'on a $answer answer is shown without its detail, which the server logs',
		async ({ answer, detail, leaks }) => {
			registry.list = answer;
			const { status, html } = await requestPage(app, '');
			expect(status).toBe(200);
			for (const leak of leaks) expect(html).not.toContain(leak);
			expect(log.text()).toContain(detail);
			expect(html).toContain(messages.package_list_failed);
		},
		PAGE_LIMIT_MS
	);
});

describe('an unreachable registry', () => {
	let app: AppServer;
	let log: ErrorLog;

	beforeAll(async () => {
		const gone = startRegistryStub();
		await gone.stop();
		app = await startAppServer(gone.url);
	}, START_LIMIT_MS);

	beforeEach(() => {
		log = recordErrorLog();
	});

	afterEach(() => log.restore());

	afterAll(() => app.close(), START_LIMIT_MS);

	test(
		'leaves the offline screen without the connection error, which the server logs',
		async () => {
			const { status, html } = await requestPage(app, '');
			expect(status).toBe(200);
			expect(html).toContain(messages.offline_auto_retry);
			expect(html).not.toMatch(CONNECTION_ERROR);
			expect(log.text()).toMatch(CONNECTION_ERROR);
		},
		PAGE_LIMIT_MS
	);
});
