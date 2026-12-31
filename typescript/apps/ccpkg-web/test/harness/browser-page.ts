const WAIT_LIMIT_MS = 15_000;
const WAIT_STEP_MS = 25;
/** Delay every repeating timer of a page is shortened to, so polls run within a test. */
const POLL_DELAY_MS = 100;
/** Bound on the focus moves tried before an element counts as unreachable by keyboard. */
const TAB_LIMIT = 50;

/** Runs before the page's own scripts: shortens the polls and counts the liveness probes. */
const INSTRUMENTATION = `(() => {
	const repeat = window.setInterval.bind(window);
	window.setInterval = (handler, delay, ...rest) =>
		repeat(handler, Math.min(delay, ${POLL_DELAY_MS}), ...rest);
	const send = window.fetch.bind(window);
	window.livenessProbes = 0;
	window.fetch = (...request) => {
		if (String(request[0]).endsWith('/api/health')) window.livenessProbes += 1;
		return send(...request);
	};
})()`;

/** One call the page made to its console. */
export interface ConsoleMessage {
	level: string;
	text: string;
}

/** A headless browser tab, driven by native mouse and keyboard events. */
export interface BrowserPage {
	readonly view: Bun.WebView;
	readonly messages: ConsoleMessage[];
	/** Loads a page in a locale and waits until its client took over and probed the registry. */
	visit(url: string, locale?: string): Promise<void>;
	until(expression: string, awaited: string): Promise<void>;
	/** Clicks the centre of the element the expression evaluates to. */
	click(element: string): Promise<void>;
	/** Moves the focus with the Tab key until the focused element matches the selector. */
	tabTo(selector: string): Promise<void>;
}

const describeArgument = (argument: unknown): string =>
	typeof argument === 'object' && argument !== null && 'description' in argument
		? String(argument.description)
		: String(argument);

/** Opens a tab in a headless browser of the tests' own. */
export const openBrowserPage = async (): Promise<BrowserPage> => {
	const messages: ConsoleMessage[] = [];
	const view = new Bun.WebView({
		// `url: false` never attaches to a browser the user is running.
		backend: { type: 'chrome', url: false },
		console: (level, ...args) => {
			messages.push({ level, text: args.map(describeArgument).join(' ') });
		}
	});
	await view.navigate('about:blank');
	await view.cdp('Page.enable');
	await view.cdp('Page.addScriptToEvaluateOnNewDocument', { source: INSTRUMENTATION });

	const until = async (expression: string, awaited: string): Promise<void> => {
		const deadline = Date.now() + WAIT_LIMIT_MS;
		while (!(await view.evaluate(expression))) {
			if (Date.now() > deadline) throw new Error(`timed out waiting for ${awaited}`);
			await Bun.sleep(WAIT_STEP_MS);
		}
	};

	return {
		view,
		messages,
		until,
		visit: async (url, locale = 'en') => {
			await view.cdp('Network.setCookie', { name: 'PARAGLIDE_LOCALE', value: locale, url });
			await view.navigate(url);
			await until('window.livenessProbes > 0', 'the first liveness probe');
		},
		click: async (element) => {
			const centre = await view.evaluate<{ x: number; y: number }>(`(() => {
				const box = (${element}).getBoundingClientRect();
				return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
			})()`);
			await view.click(centre.x, centre.y);
		},
		tabTo: async (selector) => {
			const focused = `document.activeElement?.matches(${JSON.stringify(selector)}) === true`;
			for (let move = 0; move < TAB_LIMIT; move += 1) {
				await view.press('Tab');
				if (await view.evaluate(focused)) return;
			}
			throw new Error(`the keyboard does not reach ${selector}`);
		}
	};
};
