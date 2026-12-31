import { afterAll, beforeAll, beforeEach, describe, expect, test } from 'bun:test';
import { startAppServer, type AppServer } from '../harness/app-server.js';
import { openBrowserPage, type BrowserPage } from '../harness/browser-page.js';
import { PAGE_LIMIT_MS, START_LIMIT_MS } from '../harness/limits.js';
import { REBUILT_REPOSITORY, startRegistryStub, type RegistryStub } from '../harness/registry-stub.js';

const repositoryLink = `a[href="${REBUILT_REPOSITORY}"]`;
const cardName = (name: string) =>
	`[...document.querySelectorAll('main li span')].find((span) => span.textContent.trim() === '${name}')`;
const card = (name: string) => `${cardName(name)}.closest('li')`;

/** Records the followed link instead of leaving the page or opening a tab. */
const HOLD_LINKS = `window.addEventListener('click', (event) => {
	window.followed = event.target.closest('a')?.href ?? null;
	event.preventDefault();
	event.stopImmediatePropagation();
}, true)`;

describe('package cards', () => {
	let registry: RegistryStub;
	let app: AppServer;
	let page: BrowserPage;

	const untilPackageShown = (name: string) =>
		page.until(
			`location.pathname === '/package/${name}' && document.querySelector('h1').textContent.trim() === '${name}'`,
			`the page of ${name}`
		);

	beforeAll(async () => {
		registry = startRegistryStub();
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
		'hydrate the server markup without a mismatch',
		async () => {
			await page.visit(app.url);
			expect(page.messages.filter(({ text }) => text.includes('hydration'))).toEqual([]);
		},
		PAGE_LIMIT_MS
	);

	test.each(['bzip2', 'curl', 'zlib'])(
		'open %s with the mouse',
		async (name) => {
			await page.visit(app.url);
			await page.click(cardName(name));
			await untilPackageShown(name);
		},
		PAGE_LIMIT_MS
	);

	test(
		'open the package from a badge that links no repository',
		async () => {
			await page.visit(app.url);
			await page.click(`${card('curl')}.querySelector('[aria-label="Archive"]')`);
			await untilPackageShown('curl');
		},
		PAGE_LIMIT_MS
	);

	test(
		'open the package from the mirrored chevron of a right-to-left page',
		async () => {
			await page.visit(app.url, 'ar');
			await page.click(`[...${card('zlib')}.querySelectorAll('svg')].at(-1)`);
			await untilPackageShown('zlib');
		},
		PAGE_LIMIT_MS
	);

	test(
		'open the package with the keyboard',
		async () => {
			await page.visit(app.url);
			await page.tabTo('a[href$="package/zlib"]');
			await page.view.press('Enter');
			await untilPackageShown('zlib');
		},
		PAGE_LIMIT_MS
	);

	test(
		'follow the repository link with the mouse',
		async () => {
			await page.visit(app.url);
			await page.view.evaluate(HOLD_LINKS);
			await page.click(`document.querySelector('${repositoryLink}')`);
			expect(await page.view.evaluate('window.followed')).toBe(REBUILT_REPOSITORY);
		},
		PAGE_LIMIT_MS
	);

	test(
		'follow the repository link with the keyboard',
		async () => {
			await page.visit(app.url);
			await page.view.evaluate(HOLD_LINKS);
			await page.tabTo(repositoryLink);
			await page.view.press('Enter');
			await page.until('window.followed !== undefined', 'the followed link');
			expect(await page.view.evaluate('window.followed')).toBe(REBUILT_REPOSITORY);
		},
		PAGE_LIMIT_MS
	);
});
