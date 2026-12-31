import { afterAll, beforeAll, beforeEach, describe, expect, test } from 'bun:test';
import { startAppServer, type AppServer } from '../harness/app-server.js';
import { openBrowserPage, type BrowserPage } from '../harness/browser-page.js';
import { PAGE_LIMIT_MS, START_LIMIT_MS } from '../harness/limits.js';
import { record, startRegistryStub, type RegistryStub } from '../harness/registry-stub.js';

/** One dependency named twice, and one version recorded twice. */
const REPEATING = record('curl', {
	deps: [
		{ name: 'zlib', req: '>=1' },
		{ name: 'zlib', req: '<2' }
	]
});

const count = (selector: string) => `document.querySelectorAll(${JSON.stringify(selector)}).length`;

describe('a registry repeating an entry', () => {
	let registry: RegistryStub;
	let app: AppServer;
	let page: BrowserPage;

	const failures = () => page.messages.filter(({ level }) => level === 'error');

	beforeAll(async () => {
		registry = startRegistryStub();
		registry.packages.push('bzip2');
		registry.published.set('curl', [REPEATING, REPEATING]);
		app = await startAppServer(registry.url);
	}, START_LIMIT_MS);

	beforeEach(async () => {
		page?.view.close();
		page = await openBrowserPage();
	}, PAGE_LIMIT_MS);

	afterAll(async () => {
		page?.view.close();
		await app.close();
		await registry.stop();
	}, START_LIMIT_MS);

	test(
		'leaves the list of packages working',
		async () => {
			await page.visit(app.url);
			expect(await page.view.evaluate(count('main li a[aria-label="bzip2"]'))).toBe(2);
			expect(failures()).toEqual([]);
		},
		PAGE_LIMIT_MS
	);

	test(
		'leaves the page of a package working, each entry shown',
		async () => {
			await page.visit(new URL('package/curl', app.url).href);
			expect(await page.view.evaluate(count('main a[href$="package/zlib"]'))).toBe(4);
			expect(failures()).toEqual([]);
		},
		PAGE_LIMIT_MS
	);
});
