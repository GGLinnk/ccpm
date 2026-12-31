import { afterAll, beforeAll, describe, expect, test } from 'bun:test';
import messages from '../../messages/en.json';
import { startAppServer, type AppServer } from '../harness/app-server.js';
import { PAGE_LIMIT_MS, START_LIMIT_MS } from '../harness/limits.js';
import { startRegistryStub, type RegistryStub } from '../harness/registry-stub.js';
import { requestPage } from '../harness/request-page.js';

describe('an unpublished package', () => {
	let registry: RegistryStub;
	let app: AppServer;

	beforeAll(async () => {
		registry = startRegistryStub();
		app = await startAppServer(registry.url);
	}, START_LIMIT_MS);

	afterAll(async () => {
		await app.close();
		await registry.stop();
	}, START_LIMIT_MS);

	test(
		'answers 404 with the error page',
		async () => {
			const { status, html } = await requestPage(app, 'package/no-such-package');
			expect(status).toBe(404);
			expect(html).toContain(messages.back_to_packages);
		},
		PAGE_LIMIT_MS
	);

	test(
		'answers 404 for a name the registry cannot hold',
		async () => {
			const { status, html } = await requestPage(app, 'package/no%20such%20package');
			expect(status).toBe(404);
			expect(html).toContain(messages.back_to_packages);
		},
		PAGE_LIMIT_MS
	);
});
