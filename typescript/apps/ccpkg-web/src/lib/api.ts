import { registryUrl } from './registry';

/** How a package version got into the registry. */
export type Origin = 'archive' | 'rebuild' | 'manifest';

/** Upstream coordinates carried by rebuilt packages when the registry knows them. */
export interface OriginSource {
	git?: string;
	rev?: string;
}

/** One newline-delimited record from the sparse index. */
export interface PackageRecord {
	name: string;
	vers: string;
	deps: Dependency[];
	cksum: string;
	links?: string;
	yanked: boolean;
	origin?: Origin;
	source?: OriginSource;
}

export interface Dependency {
	name: string;
	req: string;
}

/** Compact entry returned by the list endpoint; carries the latest version's origin. */
export interface PackageSummary {
	name: string;
	origin?: Origin;
	source?: OriginSource;
}

const get = async (path: string): Promise<Response> => {
	const res = await fetch(`${registryUrl()}${path}`);
	if (!res.ok) {
		throw new Error(`registry responded ${res.status} for ${path}`);
	}
	return res;
};

/** Whether the registry backend answers its health check. Server-side only. */
export const isRegistryOnline = async (): Promise<boolean> => {
	try {
		const res = await fetch(`${registryUrl()}/health`, {
			signal: AbortSignal.timeout(3000)
		});
		return res.ok;
	} catch {
		return false;
	}
};

/** Every package known to the registry, sorted by name. Accepts the legacy
 *  `string[]` shape so older servers still parse; those entries surface as
 *  summaries with no origin set. */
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
