import { CCPKG_REQUEST_TIMEOUT_MS } from '$app/env/private';
import { registryUrl } from './address.js';
import { RegistryPayloadError } from './errors/payload.js';
import { RegistryStatusError } from './errors/status.js';
import { RegistryTimeoutError } from './errors/timeout.js';
import { RegistryUnreachableError } from './errors/unreachable.js';
import { readPackageRecord, type PackageRecord } from './model/package-record.js';
import { readPackageSummary, type PackageSummary } from './model/package-summary.js';
import { MAX_PACKAGE_NAME_LENGTH } from './payload/limits.js';
import { readList } from './payload/read-list.js';
import { requestLimitMs } from './request-limit.js';

/** The JSON the registry answers a path with, unchecked. */
const getJson = async (path: string): Promise<unknown> => {
	const limitMs = requestLimitMs(CCPKG_REQUEST_TIMEOUT_MS);
	// One limit covers the whole request, the reading of its body included.
	const signal = AbortSignal.timeout(limitMs);
	let response: Response;
	try {
		response = await fetch(`${registryUrl()}${path}`, { signal });
	} catch (cause) {
		if (signal.aborted) throw new RegistryTimeoutError(path, limitMs, cause);
		throw new RegistryUnreachableError(path, cause);
	}
	if (!response.ok) throw new RegistryStatusError(path, response.status);
	try {
		return await response.json();
	} catch (cause) {
		if (signal.aborted) throw new RegistryTimeoutError(path, limitMs, cause);
		throw new RegistryPayloadError(path, cause);
	}
};

/** Status the registry answers for a package name it cannot hold. */
const NAME_REFUSED_STATUS = 400;

/**
 * A package name as one segment of a registry path.
 * @remarks
 * The registry reads the segment without decoding it, so `+` and `@`, which its names take, stay as they are.
 * Every character its names cannot take is still encoded.
 */
const nameSegment = (name: string): string =>
	encodeURIComponent(name).replaceAll('%2B', '+').replaceAll('%40', '@');

/** Time the registry has to answer its health check before it counts as offline. */
const HEALTH_TIMEOUT_MS = 3000;

/** Whether the registry backend answers its health check. Server-side only. */
export const isRegistryOnline = async (): Promise<boolean> => {
	const path = '/health';
	try {
		const response = await fetch(`${registryUrl()}${path}`, {
			signal: AbortSignal.timeout(HEALTH_TIMEOUT_MS)
		});
		if (!response.ok) console.error(new RegistryStatusError(path, response.status));
		return response.ok;
	} catch (cause) {
		console.error(new RegistryUnreachableError(path, cause));
		return false;
	}
};

/** Every package known to the registry, sorted by name. */
export const fetchPackages = async (): Promise<PackageSummary[]> => {
	const path = '/api/v1/packages';
	const summaries = readList(path, await getJson(path), readPackageSummary);
	return summaries.sort((left, right) => left.name.localeCompare(right.name));
};

/**
 * Every published record for one package, newest version first.
 * @remarks
 * A name the registry cannot hold has no record.
 */
export const fetchPackageRecords = async (name: string): Promise<PackageRecord[]> => {
	if (name.length > MAX_PACKAGE_NAME_LENGTH) return [];
	const path = `/api/v1/packages/${nameSegment(name)}`;
	try {
		return readList(path, await getJson(path), readPackageRecord).reverse();
	} catch (failure) {
		if (failure instanceof RegistryStatusError && failure.status === NAME_REFUSED_STATUS) return [];
		throw failure;
	}
};
