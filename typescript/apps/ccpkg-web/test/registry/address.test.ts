import { beforeEach, describe, expect, test } from 'bun:test';
import { setRegistrySettings } from '../harness/registry-settings.js';

const configure = (server?: string, url?: string) => setRegistrySettings({ server, url });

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
