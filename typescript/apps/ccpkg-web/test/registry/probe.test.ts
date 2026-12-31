import { afterEach, beforeEach, describe, expect, mock, spyOn, test, type Mock } from 'bun:test';
import { probeRegistry } from '../../src/lib/registry/probe.js';
import { answerFetch, silence } from '../harness/fetch-answer.js';

const LIMIT_MS = 50;
/** Long enough for the limit to have run out, short enough to fail within the test. */
const STILL_WAITING_MS = 1000;

describe('liveness probe of the browser', () => {
	let warn: Mock<typeof console.warn>;
	const warned = (): string => warn.mock.calls.map((call) => Bun.inspect(call)).join('\n');

	beforeEach(() => {
		warn = spyOn(console, 'warn').mockImplementation(() => {});
	});

	afterEach(() => mock.restore());

	test.each([true, false])('reports the registry online as %p, silently', async (online) => {
		answerFetch(async () => Response.json({ online }));
		expect(await probeRegistry()).toBe(online);
		expect(warn).not.toHaveBeenCalled();
	});

	test('logs a request that fails, with its cause', async () => {
		answerFetch(() => Promise.reject(new Error('network down')));
		expect(await probeRegistry()).toBe(false);
		expect(warned()).toContain('/api/health');
		expect(warned()).toContain('network down');
	});

	test('logs the status of a refused request', async () => {
		answerFetch(async () => new Response('broken', { status: 502 }));
		expect(await probeRegistry()).toBe(false);
		expect(warned()).toContain('/api/health');
		expect(warned()).toContain('502');
	});

	test('logs an answer that is not JSON', async () => {
		answerFetch(async () => new Response('<not json>'));
		expect(await probeRegistry()).toBe(false);
		expect(warned()).toContain('SyntaxError');
	});

	test('gives up on a server that never answers, and logs it', async () => {
		answerFetch((_input, init) => silence(init));
		const stillWaiting = Bun.sleep(STILL_WAITING_MS).then(() => 'still waiting');
		const probed = Promise.race([probeRegistry(LIMIT_MS), stillWaiting]);
		expect(await probed).toBe(false);
		expect(warned()).toContain('/api/health');
		expect(warned()).toContain('TimeoutError');
	});
});
