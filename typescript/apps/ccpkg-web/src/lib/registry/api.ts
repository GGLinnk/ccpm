import { registryUrl } from './address.js';
import type { PackageRecord } from './package-record.js';
import type { PackageSummary } from './package-summary.js';

const get = async (path: string): Promise<Response> => {
	const res = await fetch(`${registryUrl()}${path}`);
	if (!res.ok) {
		throw new Error(`registry responded ${res.status} for ${path}`);
	}
	return res;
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
	const res = await get('/api/v1/packages');
	const payload = (await res.json()) as Array<string | PackageSummary>;
	const summaries: PackageSummary[] = payload.map((entry) =>
		typeof entry === 'string' ? { name: entry } : entry
	);
	return summaries.sort((a, b) => a.name.localeCompare(b.name));
};

/** Every published record for one package, newest version first. */
export const fetchPackageRecords = async (name: string): Promise<PackageRecord[]> => {
	const res = await get(`/api/v1/packages/${encodeURIComponent(name)}`);
	const records = (await res.json()) as PackageRecord[];
	return records.reverse();
};
