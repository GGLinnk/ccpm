import { CCPKG_SERVER, CCPKG_URL } from '$app/env/private';

/** Address the server queries the registry backend at. Server-side only. */
export const registryUrl = (): string =>
	(CCPKG_SERVER ?? 'http://localhost:8080').replace(/\/+$/, '');

/** Canonical public URL of the registry, shown in the UI. Server-side only. */
export const canonicalUrl = (): string =>
	(CCPKG_URL ?? 'https://pkg.ccpm-rs.com').replace(/\/+$/, '');
