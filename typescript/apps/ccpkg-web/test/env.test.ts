import { describe, expect, test } from 'bun:test';
import { variables } from '../src/env.js';

const validate = (name: keyof typeof variables, value: string | undefined) =>
	variables[name].schema['~standard'].validate(value);

describe('environment variables', () => {
	test('declares the variables a deployment sets', () => {
		expect(Object.keys(variables).sort()).toEqual([
			'CCPKG_REQUEST_TIMEOUT_MS',
			'CCPKG_SERVER',
			'CCPKG_URL'
		]);
	});

	const NAMES = ['CCPKG_REQUEST_TIMEOUT_MS', 'CCPKG_SERVER', 'CCPKG_URL'] as const;

	test.each(NAMES)('lets the server start with %s unset', (name) => {
		expect(validate(name, undefined)).toEqual({ value: undefined });
	});

	test.each(NAMES)('passes %s through verbatim', (name) => {
		expect(validate(name, 'http://registry:8080/')).toEqual({ value: 'http://registry:8080/' });
	});
});
