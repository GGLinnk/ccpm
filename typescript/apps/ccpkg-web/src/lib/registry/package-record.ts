import type { Dependency } from './dependency.js';
import type { Origin } from './origin.js';
import type { OriginSource } from './origin-source.js';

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
