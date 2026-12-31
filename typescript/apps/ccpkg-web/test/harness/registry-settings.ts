import { mock } from 'bun:test';

/** Address the unit tests give the registry. */
export const TEST_REGISTRY = 'http://registry.test';

/**
 * Stands in for the environment the server reads its registry settings from.
 * @remarks
 * Every variable is given on each call: a module mock keeps the values it is not given again.
 */
export const setRegistrySettings = (settings: { requestTimeoutMs?: string } = {}): void => {
	mock.module('$app/env/private', () => ({
		CCPKG_SERVER: TEST_REGISTRY,
		CCPKG_URL: undefined,
		CCPKG_REQUEST_TIMEOUT_MS: settings.requestTimeoutMs
	}));
};
