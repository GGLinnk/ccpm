import { afterAll, beforeAll, describe, expect, test } from 'bun:test';
import messages from '../../messages/en.json';
import { startAppServer, type AppServer } from '../harness/app-server.js';
import { openBrowserPage, type BrowserPage } from '../harness/browser-page.js';
import { PAGE_LIMIT_MS, START_LIMIT_MS } from '../harness/limits.js';
import { startRegistryStub, type RegistryStub } from '../harness/registry-stub.js';

/** Records where the status line's dot sits each time the line changes. */
const RECORD_STATUS = `(() => {
	const dot = document.querySelector('.animate-pulse');
	const line = dot.parentElement;
	window.statuses = [];
	const record = () => window.statuses.push({ x: dot.getBoundingClientRect().x, text: line.innerText.trim() });
	new MutationObserver(record).observe(line, { subtree: true, childList: true, characterData: true, attributes: true });
	record();
})()`;

const seen = (text: string) => `window.statuses.some((status) => status.text === ${JSON.stringify(text)})`;

describe('the offline screen', () => {
	let registry: RegistryStub;
	let app: AppServer;
	let page: BrowserPage;

	beforeAll(async () => {
		registry = startRegistryStub();
		registry.healthy = false;
		app = await startAppServer(registry.url);
		page = await openBrowserPage();
	}, START_LIMIT_MS);

	afterAll(async () => {
		page?.view.close();
		await app.close();
		await registry.stop();
	}, START_LIMIT_MS);

	test(
		'keeps its status line in place while the text changes',
		async () => {
			await page.visit(app.url);
			await page.view.evaluate(RECORD_STATUS);
			await page.until(seen(messages.offline_checking), 'a probe of the registry');
			// The second phase of the schedule counts down from two digits.
			await page.until(
				seen(messages.offline_next_attempt.replace('{seconds}', '10')),
				'the longer countdown'
			);
			const places = await page.view.evaluate<number[]>(
				'[...new Set(window.statuses.map((status) => status.x))]'
			);
			expect(places).toHaveLength(1);
		},
		PAGE_LIMIT_MS
	);
});
