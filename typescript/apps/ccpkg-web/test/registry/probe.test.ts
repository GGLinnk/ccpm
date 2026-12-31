import { afterEach, beforeEach, describe, expect, mock, spyOn, test, type Mock } from 'bun:test';
import { probeRegistry } from '../../src/lib/registry/probe.js';

const answer = (response: () => Promise<Response>) =>
	spyOn(globalThis, 'fetch').mockImplementation(Object.assign(response, { preconnect: fetch.preconnect }));

describe('liveness probe of the browser', () => {
	let warn: Mock<typeof console.warn>;
	const warned = (): string => warn.mock.calls.map((call) => Bun.inspect(call)).join('\n');

	beforeEach(() => {
		warn = spyOn(console, 'warn').mockImplementation(() => {});
	});

	afterEach(() => mock.restore());

	test.each([true, false])('reports the registry online as %p, silently', async (online) => {
		answer(async () => Response.json({ online }));
		expect(await probeRegistry()).toBe(online);
		expect(warn).not.toHaveBeenCalled();
	});

	test('logs a request that fails, with its cause', async () => {
		answer(() => Promise.reject(new Error('network down')));
		expect(await probeRegistry()).toBe(false);
		expect(warned()).toContain('/api/health');
		expect(warned()).toContain('network down');
	});

	test('logs the status of a refused request', async () => {
		answer(async () => new Response('broken', { status: 502 }));
		expect(await probeRegistry()).toBe(false);
		expect(warned()).toContain('/api/health');
		expect(warned()).toContain('502');
	});

	test('logs an answer that is not JSON', async () => {
		answer(async () => new Response('<not json>'));
		expect(await probeRegistry()).toBe(false);
		expect(warned()).toContain('SyntaxError');
	});
});
