import { env } from '$env/dynamic/private';

/** Address the server queries the registry backend at. Server-side only. */
export const registryUrl = (): string =>
	(env.CCPKG_SERVER ?? 'http://localhost:8080').replace(/\/+$/, '');

/** Canonical public URL of the registry, shown in the UI. Server-side only. */
export const canonicalUrl = (): string =>
	(env.CCPKG_URL ?? 'https://pkg.ccpm-rs.com').replace(/\/+$/, '');
