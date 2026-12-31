import { afterEach, beforeEach, describe, expect, mock, spyOn, test, type Mock } from 'bun:test';
import { answerFetch, failureOf } from '../harness/fetch-answer.js';
import { setRegistrySettings } from '../harness/registry-settings.js';
import { record } from '../harness/registry-stub.js';

setRegistrySettings();
const { fetchPackageRecords, fetchPackages } = await import('../../src/lib/registry/api.js');

const registryAnswers = (payload: unknown) => answerFetch(async () => Response.json(payload));

/** The entry the list makes of one summary. */
const listed = async (entry: object) => {
	registryAnswers([entry]);
	return (await fetchPackages())[0];
};

/** The record the frontend makes of one sent record. */
const published = async (parts: Record<string, unknown>) => {
	registryAnswers([record('zlib', parts)]);
	return (await fetchPackageRecords('zlib'))[0];
};

describe('what the frontend keeps of a registry answer', () => {
	let warn: Mock<typeof console.warn>;
	const warned = (): string => warn.mock.calls.map((call) => call.join(' ')).join('\n');

	beforeEach(() => {
		warn = spyOn(console, 'warn').mockImplementation(() => {});
	});

	afterEach(() => mock.restore());

	test.each(['https://git.example.test/zlib.git', 'http://git.example.test/zlib.git'])(
		'keeps the repository address %s',
		async (git) => {
			const origin = { origin: 'rebuild' as const, source: { git } };
			expect(await listed({ name: 'zlib', ...origin })).toEqual({ name: 'zlib', ...origin });
			expect((await published(origin))?.source?.git).toBe(git);
			expect(warn).not.toHaveBeenCalled();
		}
	);

	test.each([
		'javascript:alert(1)',
		'JavaScript:alert(1)',
		' javascript:alert(1)',
		'data:text/html,x',
		'git://git.example.test/zlib.git',
		'git@git.example.test:zlib.git',
		'/zlib.git',
		''
	])('leaves out the repository address %p, and says so', async (git) => {
		const entry = await listed({ name: 'zlib', origin: 'rebuild', source: { git } });
		expect(entry).toMatchObject({ name: 'zlib', origin: 'rebuild' });
		expect(entry?.source?.git).toBeUndefined();
		expect((await published({ origin: 'rebuild', source: { git, rev: 'abc' } }))?.source).toEqual({
			rev: 'abc'
		});
		expect(warned()).toContain('source.git');
	});

	test.each(['sideload', 'toString', 5])('leaves out the unknown origin %p, and says so', async (origin) => {
		const entry = await listed({ name: 'zlib', origin });
		expect(entry?.name).toBe('zlib');
		expect(entry?.origin).toBeUndefined();
		expect((await published({ origin }))?.origin).toBeUndefined();
		expect(warned()).toContain('origin');
	});

	test('leaves out each list entry that is no package, keeping the others', async () => {
		const tooLong = 'n'.repeat(129);
		registryAnswers([null, 5, {}, '', tooLong, { name: tooLong }, 'bzip2']);
		expect(await fetchPackages()).toEqual([{ name: 'bzip2' }]);
		expect(warned()).toContain('/api/v1/packages');
		expect(warned()).not.toContain(tooLong);
	});

	test.each([
		{ flaw: 'no version', parts: { vers: undefined } },
		{ flaw: 'a version over 64 bytes', parts: { vers: '1'.repeat(65) } },
		{ flaw: 'no checksum', parts: { cksum: undefined } },
		{ flaw: 'dependencies that are not a list', parts: { deps: 'zlib' } },
		{ flaw: 'a requirement over 128 bytes', parts: { deps: [{ name: 'a', req: '1'.repeat(129) }] } },
		{ flaw: 'a linker name over 128 bytes', parts: { links: 'l'.repeat(129) } }
	])('leaves out a record with $flaw, keeping the others', async ({ parts }) => {
		registryAnswers([record('zlib', { vers: '1.0.0' }), record('zlib', parts)]);
		expect((await fetchPackageRecords('zlib')).map((kept) => kept.vers)).toEqual(['1.0.0']);
		expect(warned()).toContain('/api/v1/packages/zlib');
	});

	test('takes a record that states no dependency and no yank', async () => {
		registryAnswers([{ name: 'zlib', vers: '1.0.0', cksum: 'aa' }]);
		expect(await fetchPackageRecords('zlib')).toEqual([
			{ name: 'zlib', vers: '1.0.0', cksum: 'aa', deps: [], yanked: false }
		]);
	});

	test.each([{ payload: {} }, { payload: 'bzip2' }, { payload: [null, {}] }])(
		'refuses an answer with nothing readable as a list: $payload',
		async ({ payload }) => {
			registryAnswers(payload);
			const failure = await failureOf(fetchPackages());
			expect(failure).toMatchObject({ name: 'RegistryShapeError', path: '/api/v1/packages' });
		}
	);

	test('takes an empty list as empty', async () => {
		registryAnswers([]);
		expect(await fetchPackages()).toEqual([]);
		expect(warn).not.toHaveBeenCalled();
	});

	test('asks nothing for a name longer than the registry holds', async () => {
		const asked = registryAnswers([]);
		expect(await fetchPackageRecords('n'.repeat(129))).toEqual([]);
		expect(asked).not.toHaveBeenCalled();
	});
});
