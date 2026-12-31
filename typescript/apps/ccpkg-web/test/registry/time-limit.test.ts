import { afterEach, describe, expect, mock, test } from 'bun:test';
import { answerFetch, failureOf, silence } from '../harness/fetch-answer.js';
import { setRegistrySettings } from '../harness/registry-settings.js';

const LIMIT_MS = 50;
/** Long enough for the limit to have run out, short enough to fail within the test. */
const STILL_WAITING_MS = 1000;

setRegistrySettings({ requestTimeoutMs: String(LIMIT_MS) });
const { fetchPackageRecords, fetchPackages } = await import('../../src/lib/registry/api.js');

/** The failure of a request, or a failed assertion when it is still pending. */
const settled = (request: Promise<unknown>) =>
	failureOf(
		Promise.race([request, Bun.sleep(STILL_WAITING_MS).then(() => 'the request is still waiting')])
	);

/** A success whose body never ends. */
const stalledBody = async (_input: unknown, init?: RequestInit) =>
	new Response(
		new ReadableStream({
			start: (controller) => {
				init?.signal?.addEventListener('abort', () => controller.error(init.signal?.reason));
			}
		})
	);

describe('a registry that stops answering', () => {
	afterEach(() => mock.restore());

	test.each([
		{ request: () => fetchPackages(), path: '/api/v1/packages', stall: 'before its answer' },
		{ request: () => fetchPackageRecords('zlib'), path: '/api/v1/packages/zlib', stall: 'before its answer' }
	])('is given up on $stall, at $path', async ({ request, path }) => {
		answerFetch((_input, init) => silence(init));
		expect(await settled(request())).toMatchObject({
			name: 'RegistryTimeoutError',
			path,
			limitMs: LIMIT_MS
		});
	});

	test('is given up on in the middle of its answer', async () => {
		answerFetch(stalledBody);
		expect(await settled(fetchPackages())).toMatchObject({
			name: 'RegistryTimeoutError',
			path: '/api/v1/packages'
		});
	});
});
