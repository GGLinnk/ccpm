import { mock } from 'bun:test';

/** Address the unit tests give the registry. */
export const TEST_REGISTRY = 'http://registry.test';

interface RegistrySettings {
	server?: string;
	url?: string;
	requestTimeoutMs?: string;
}

/**
 * Stands in for the environment the server reads its registry settings from.
 * @remarks
 * Every variable is given on each call: a module mock keeps the values it is not given again.
 * The mock lasts for the whole test process, so every file that needs one sets it here, with every variable.
 */
export const setRegistrySettings = (settings: RegistrySettings = {}): void => {
	const { server, url, requestTimeoutMs } = { server: TEST_REGISTRY, ...settings };
	mock.module('$app/env/private', () => ({
		CCPKG_SERVER: server,
		CCPKG_URL: url,
		CCPKG_REQUEST_TIMEOUT_MS: requestTimeoutMs
	}));
};
