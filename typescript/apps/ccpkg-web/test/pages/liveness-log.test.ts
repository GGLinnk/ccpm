import { afterAll, beforeAll, beforeEach, describe, expect, test } from 'bun:test';
import messages from '../../messages/en.json';
import { startAppServer, type AppServer } from '../harness/app-server.js';
import { openBrowserPage, type BrowserPage } from '../harness/browser-page.js';
import { recordErrorLog } from '../harness/error-log.js';
import { PAGE_LIMIT_MS, START_LIMIT_MS } from '../harness/limits.js';
import { startRegistryStub, type RegistryStub } from '../harness/registry-stub.js';
import { requestPage } from '../harness/request-page.js';

const BANNER_SHOWN = `document.body.innerText.includes(${JSON.stringify(messages.registry_offline)})`;
const HEALTH_ROUTE = '/api/health';
const LOG_WAIT_MS = 10_000;
const LOG_STEP_MS = 100;

describe('failed liveness checks', () => {
	let registry: RegistryStub;
	let app: AppServer;
	let page: BrowserPage;

	/** Makes the browser's own probe request fail, not only the answer it carries. */
	const breakProbe = async () => {
		await page.view.cdp('Network.enable');
		await page.view.cdp('Network.setBlockedURLs', { urls: [`*${HEALTH_ROUTE}`] });
	};

	const expectProbeFailureLogged = async () => {
		const reported = () =>
			page.messages.some(
				({ level, text }) => ['warning', 'error'].includes(level) && text.includes(HEALTH_ROUTE)
			);
		const deadline = Date.now() + LOG_WAIT_MS;
		while (!reported() && Date.now() < deadline) await Bun.sleep(LOG_STEP_MS);
		expect(reported()).toBe(true);
	};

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
		'are logged by an open page, which reports the registry offline',
		async () => {
			await page.visit(app.url);
			await breakProbe();
			await page.until(BANNER_SHOWN, 'the offline banner');
			await expectProbeFailureLogged();
		},
		PAGE_LIMIT_MS
	);

	test(
		'are logged by the offline screen',
		async () => {
			registry.healthy = false;
			await page.visit(app.url);
			await breakProbe();
			await expectProbeFailureLogged();
		},
		PAGE_LIMIT_MS
	);

	test(
		'are logged by the server when the registry answers an error',
		async () => {
			await requestPage(app, 'api/health');
			registry.healthy = false;
			const log = recordErrorLog();
			try {
				await requestPage(app, 'api/health');
				expect(log.text()).toContain('503');
			} finally {
				log.restore();
			}
		},
		PAGE_LIMIT_MS
	);

	test(
		'are logged by the server when the registry is unreachable',
		async () => {
			const gone = startRegistryStub();
			await gone.stop();
			const stranded = await startAppServer(gone.url);
			const log = recordErrorLog();
			try {
				const { html } = await requestPage(stranded, 'api/health');
				expect(html).toBe('{"online":false}');
				expect(log.text()).toMatch(/ECONNREFUSED|ConnectionRefused|Unable to connect/);
			} finally {
				log.restore();
				await stranded.close();
			}
		},
		START_LIMIT_MS
	);
});
