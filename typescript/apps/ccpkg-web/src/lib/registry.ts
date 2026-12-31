import { CCPKG_SERVER, CCPKG_URL } from '$app/env/private';

const withoutTrailingSlashes = (address: string): string => address.replace(/\/+$/, '');

/**
 * Address the server queries the registry backend at.
 * Server-side only.
 */
export const registryUrl = (): string =>
	withoutTrailingSlashes(CCPKG_SERVER ?? 'http://localhost:8080');

/**
 * Canonical public URL of the registry, shown in the UI.
 * Server-side only.
 */
export const canonicalUrl = (): string =>
	withoutTrailingSlashes(CCPKG_URL ?? 'https://pkg.ccpm-rs.com');
