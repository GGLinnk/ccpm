import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, spyOn, test, type Mock } from 'bun:test';
import messages from '../../messages/en.json';
import { startAppServer, type AppServer } from '../harness/app-server.js';
import { openBrowserPage, type BrowserPage } from '../harness/browser-page.js';
import { PAGE_LIMIT_MS, START_LIMIT_MS } from '../harness/limits.js';
import { startRegistryStub, type RegistryStub } from '../harness/registry-stub.js';
import { requestPage } from '../harness/request-page.js';

/** English sentences SvelteKit words its own errors with. */
const FRAMEWORK_TEXT = /Not Found|Internal Error/;

/** Lets the next request for a page's data fail as a dropped connection does. */
const DROP_NEXT_DATA_REQUEST = `(() => {
	const send = window.fetch;
	let dropped = false;
	window.fetch = (...request) => {
		if (!dropped && String(request[0]?.url ?? request[0]).includes('__data.json')) {
			dropped = true;
			return Promise.reject(new TypeError('the connection dropped'));
		}
		return send(...request);
	};
})()`;

const shown = (text: string) => `document.querySelector('main').innerText.includes(${JSON.stringify(text)})`;

describe('the error page', () => {
	let registry: RegistryStub;
	let app: AppServer;
	let error: Mock<typeof console.error>;
	let page: BrowserPage;

	const logged = () => error.mock.calls.map((call) => Bun.inspect(call)).join('\n');

	beforeAll(async () => {
		registry = startRegistryStub();
		app = await startAppServer(registry.url);
	}, START_LIMIT_MS);

	beforeEach(() => {
		registry.records = 'data';
		error = spyOn(console, 'error').mockImplementation(() => {});
	});

	afterEach(() => error.mockRestore());

	afterAll(async () => {
		page?.view.close();
		await app.close();
		await registry.stop();
	}, START_LIMIT_MS);

	test(
		'names an unknown package in the words of the locale',
		async () => {
			const { status, html } = await requestPage(app, 'package/no-such-package');
			expect(status).toBe(404);
			expect(html).toContain(String(messages.package_not_found).replace('{name}', 'no-such-package'));
		},
		PAGE_LIMIT_MS
	);

	test(
		'words an address leading nowhere from the locale',
		async () => {
			const { status, html } = await requestPage(app, 'no/such/page');
			expect(status).toBe(404);
			expect(html).toContain(String(messages.page_not_found));
			expect(html).not.toMatch(FRAMEWORK_TEXT);
		},
		PAGE_LIMIT_MS
	);

	test(
		'words an unexpected failure from the locale, and the server logs its cause',
		async () => {
			registry.records = 'status';
			const { status, html } = await requestPage(app, 'package/zlib');
			expect(status).toBe(500);
			expect(html).toContain(String(messages.unexpected_error));
			expect(html).not.toMatch(FRAMEWORK_TEXT);
			expect(logged()).toContain('RegistryStatusError');
		},
		PAGE_LIMIT_MS
	);

	test(
		'words a failure met in the browser from the locale',
		async () => {
			page = await openBrowserPage();
			await page.visit(app.url);
			await page.view.evaluate(DROP_NEXT_DATA_REQUEST);
			// From the keyboard: a pointer preloads the page, and the preload would meet the failure.
			await page.tabTo('main a[href$="package/curl"]');
			await page.view.press('Enter');
			await page.until(shown(String(messages.unexpected_error)), 'the message of the locale');
			expect(await page.view.evaluate("document.querySelector('main').innerText")).not.toMatch(
				FRAMEWORK_TEXT
			);
			expect(page.messages.map(({ text }) => text).join('\n')).toContain('the connection dropped');
		},
		PAGE_LIMIT_MS
	);
});
