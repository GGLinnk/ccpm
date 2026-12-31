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

/** Time the registry has to answer its health check before it counts as offline. */
const HEALTH_TIMEOUT_MS = 3000;

/** Whether the registry backend answers its health check. Server-side only. */
export const isRegistryOnline = async (): Promise<boolean> => {
	try {
		const res = await fetch(`${registryUrl()}/health`, {
			signal: AbortSignal.timeout(HEALTH_TIMEOUT_MS)
		});
		return res.ok;
	} catch {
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

/** Every published record for one package, newest version first. */
export const fetchPackageRecords = async (name: string): Promise<PackageRecord[]> => {
	const path = `/api/v1/packages/${encodeURIComponent(name)}`;
	const records = await getJson<PackageRecord[]>(path);
	return records.reverse();
};
