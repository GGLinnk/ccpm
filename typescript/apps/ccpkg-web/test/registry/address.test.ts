import { beforeEach, describe, expect, mock, test } from 'bun:test';

const configure = (server?: string, url?: string) =>
	mock.module('$app/env/private', () => ({ CCPKG_SERVER: server, CCPKG_URL: url }));

configure();
const { canonicalUrl, registryUrl } = await import('../../src/lib/registry/address.js');

describe('registry addresses', () => {
	beforeEach(() => configure());

	test('default to a local server and the public registry', () => {
		expect(registryUrl()).toBe('http://localhost:8080');
		expect(canonicalUrl()).toBe('https://pkg.ccpm-rs.com');
	});

	test('follow the configured variables, without trailing slashes', () => {
		configure('http://ccpkg-server:8080//', 'https://registry.example.test/');
		expect(registryUrl()).toBe('http://ccpkg-server:8080');
		expect(canonicalUrl()).toBe('https://registry.example.test');
	});

	test('keep the path of an address served under a prefix', () => {
		configure('http://host/ccpkg/', 'https://example.test/registry/');
		expect(registryUrl()).toBe('http://host/ccpkg');
		expect(canonicalUrl()).toBe('https://example.test/registry');
	});
});
