import { afterAll, beforeAll, describe, expect, test } from 'bun:test';
import { startAppServer, type AppServer } from '../harness/app-server.js';
import { PAGE_LIMIT_MS, START_LIMIT_MS } from '../harness/limits.js';
import { startRegistryStub, type RegistryStub } from '../harness/registry-stub.js';
import { requestPage } from '../harness/request-page.js';

const ICON_LINK = /<link rel="(?:icon|apple-touch-icon)"[^>]*href="([^"]+)"/g;

describe('document icons', () => {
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
		'are all served as images',
		async () => {
			const { html } = await requestPage(app, '');
			const hrefs = [...html.matchAll(ICON_LINK)].map(([, href]) => href);
			expect(hrefs.length).toBeGreaterThan(0);
			for (const href of hrefs) {
				const { status, headers } = await requestPage(app, href);
				expect({ href, status }).toEqual({ href, status: 200 });
				expect(headers.get('content-type')).toStartWith('image/');
			}
		},
		PAGE_LIMIT_MS
	);
});
