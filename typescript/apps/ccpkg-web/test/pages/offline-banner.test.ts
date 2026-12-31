import { afterAll, beforeAll, beforeEach, describe, expect, test } from 'bun:test';
import messages from '../../messages/en.json';
import { startAppServer, type AppServer } from '../harness/app-server.js';
import { openBrowserPage, type BrowserPage } from '../harness/browser-page.js';
import { PAGE_LIMIT_MS, START_LIMIT_MS } from '../harness/limits.js';
import { startRegistryStub, type RegistryStub } from '../harness/registry-stub.js';

const BANNER_SHOWN = `document.body.innerText.includes(${JSON.stringify(messages.registry_offline)})`;

/** Place and size of everything the banner leaves where it is. */
const LAYOUT = `['header', 'main', 'main h1', 'main ul', 'footer'].map((selector) => {
	const box = document.querySelector(selector).getBoundingClientRect();
	return { selector, x: box.x, y: box.y, width: box.width, height: box.height };
})`;

describe('registry outage', () => {
	let registry: RegistryStub;
	let app: AppServer;
	let page: BrowserPage;

	beforeAll(async () => {
		registry = startRegistryStub();
		app = await startAppServer(registry.url);
	}, START_LIMIT_MS);

	beforeEach(async () => {
		registry.healthy = true;
		page?.view.close();
		page = await openBrowserPage();
	}, PAGE_LIMIT_MS);

	afterAll(async () => {
		page?.view.close();
		await app.close();
		await registry.stop();
	}, START_LIMIT_MS);

	test(
		'shows the banner without moving the page',
		async () => {
			await page.visit(app.url);
			const before = await page.view.evaluate(LAYOUT);
			expect(await page.view.evaluate(BANNER_SHOWN)).toBe(false);
			registry.healthy = false;
			await page.until(BANNER_SHOWN, 'the offline banner');
			expect(await page.view.evaluate(LAYOUT)).toEqual(before);
		},
		PAGE_LIMIT_MS
	);

	test(
		'removes the banner once the registry answers again',
		async () => {
			await page.visit(app.url);
			registry.healthy = false;
			await page.until(BANNER_SHOWN, 'the offline banner');
			registry.healthy = true;
			await page.until(`!${BANNER_SHOWN}`, 'the banner to leave');
		},
		PAGE_LIMIT_MS
	);

	test(
		'reloads the offline screen once the registry answers again',
		async () => {
			registry.healthy = false;
			await page.visit(app.url);
			registry.healthy = true;
			await page.until("document.querySelector('main') !== null", 'the reloaded page');
		},
		PAGE_LIMIT_MS
	);
});
