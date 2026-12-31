import { afterEach, describe, expect, mock, spyOn, test } from 'bun:test';
import { DEFAULT_REQUEST_LIMIT_MS, requestLimitMs } from '../../src/lib/registry/request-limit.js';

describe('the time limit of a registry request', () => {
	afterEach(() => mock.restore());

	test.each([undefined, ''])('is the default when the variable is %p', (stated) => {
		const warn = spyOn(console, 'warn').mockImplementation(() => {});
		expect(requestLimitMs(stated)).toBe(DEFAULT_REQUEST_LIMIT_MS);
		expect(warn).not.toHaveBeenCalled();
	});

	test('is what the deployment states', () => {
		expect(requestLimitMs('120000')).toBe(120_000);
	});

	test.each(['abc', '0', '-5', '1.5', '10s', '9999999999'])(
		'is the default, with the refused value named, for %p',
		(stated) => {
			const warn = spyOn(console, 'warn').mockImplementation(() => {});
			expect(requestLimitMs(stated)).toBe(DEFAULT_REQUEST_LIMIT_MS);
			expect(warn.mock.calls.join(' ')).toContain('CCPKG_REQUEST_TIMEOUT_MS');
			expect(warn.mock.calls.join(' ')).toContain(stated);
		}
	);
});
