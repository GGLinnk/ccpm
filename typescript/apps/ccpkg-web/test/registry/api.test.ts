import { afterEach, describe, expect, mock, spyOn, test } from 'bun:test';
import { RegistryPayloadError } from '../../src/lib/registry/errors/payload.js';
import { RegistryStatusError } from '../../src/lib/registry/errors/status.js';
import { RegistryUnreachableError } from '../../src/lib/registry/errors/unreachable.js';

mock.module('$app/env/private', () => ({ CCPKG_SERVER: 'http://registry.test', CCPKG_URL: undefined }));
const { fetchPackageRecords, fetchPackages } = await import('../../src/lib/registry/api.js');

const answer = (response: () => Promise<Response>) =>
	spyOn(globalThis, 'fetch').mockImplementation(Object.assign(response, { preconnect: fetch.preconnect }));

const failureOf = (request: Promise<unknown>): Promise<unknown> =>
	request.then(
		() => expect.unreachable('the request succeeded'),
		(failure) => failure
	);

describe('registry requests', () => {
	afterEach(() => mock.restore());

	test('report a registry that does not answer, with the cause', async () => {
		const cause = new Error('connection refused');
		answer(() => Promise.reject(cause));
		const failure = await failureOf(fetchPackages());
		expect(failure).toBeInstanceOf(RegistryUnreachableError);
		expect(failure).toMatchObject({ path: '/api/v1/packages', cause });
	});

	test('report the status of a refused request', async () => {
		answer(async () => new Response('broken', { status: 500 }));
		const failure = await failureOf(fetchPackageRecords('a b'));
		expect(failure).toBeInstanceOf(RegistryStatusError);
		expect(failure).toMatchObject({ path: '/api/v1/packages/a%20b', status: 500 });
	});

	test('ask for a name as written, which the registry reads without decoding', async () => {
		const asked = answer(async () => Response.json([]));
		await fetchPackageRecords('libstdc++@1');
		expect(asked).toHaveBeenCalledWith('http://registry.test/api/v1/packages/libstdc++@1');
	});

	test('give no record for a name the registry refuses', async () => {
		answer(async () => new Response('the package name holds a character', { status: 400 }));
		expect(await fetchPackageRecords('a b')).toEqual([]);
	});

	test('report a body that is not JSON, with the cause', async () => {
		answer(async () => new Response('<not json>'));
		const failure = await failureOf(fetchPackages());
		expect(failure).toBeInstanceOf(RegistryPayloadError);
		expect(failure).toMatchObject({ path: '/api/v1/packages', cause: expect.any(SyntaxError) });
	});

	test('list names and summaries as summaries sorted by name', async () => {
		answer(async () => Response.json([{ name: 'zlib', origin: 'archive' }, 'bzip2']));
		expect(await fetchPackages()).toEqual([{ name: 'bzip2' }, { name: 'zlib', origin: 'archive' }]);
	});

	test('give the records of a package newest first', async () => {
		answer(async () => Response.json([{ vers: '1.0.0' }, { vers: '1.1.0' }]));
		expect((await fetchPackageRecords('zlib')).map((record) => record.vers)).toEqual(['1.1.0', '1.0.0']);
	});
});
