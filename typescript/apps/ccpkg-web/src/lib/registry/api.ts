import { registryUrl } from './address.js';
import { RegistryPayloadError } from './errors/payload.js';
import { RegistryStatusError } from './errors/status.js';
import { RegistryUnreachableError } from './errors/unreachable.js';
import type { PackageRecord } from './package-record.js';
import type { PackageSummary } from './package-summary.js';

const getJson = async <Payload>(path: string): Promise<Payload> => {
	let response: Response;
	try {
		response = await fetch(`${registryUrl()}${path}`);
	} catch (cause) {
		throw new RegistryUnreachableError(path, cause);
	}
	if (!response.ok) throw new RegistryStatusError(path, response.status);
	try {
		return (await response.json()) as Payload;
	} catch (cause) {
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

/**
 * Every package known to the registry, sorted by name.
 * @remarks
 * The registry lists bare names, or summaries that also carry an origin.
 */
export const fetchPackages = async (): Promise<PackageSummary[]> => {
	const entries = await getJson<Array<string | PackageSummary>>('/api/v1/packages');
	const summaries: PackageSummary[] = entries.map((entry) =>
		typeof entry === 'string' ? { name: entry } : entry
	);
	return summaries.sort((left, right) => left.name.localeCompare(right.name));
};

/**
 * Every published record for one package, newest version first.
 * @remarks
 * A name the registry cannot hold has no record.
 */
export const fetchPackageRecords = async (name: string): Promise<PackageRecord[]> => {
	const path = `/api/v1/packages/${nameSegment(name)}`;
	try {
		const records = await getJson<PackageRecord[]>(path);
		return records.reverse();
	} catch (failure) {
		if (failure instanceof RegistryStatusError && failure.status === NAME_REFUSED_STATUS) return [];
		throw failure;
	}
};
