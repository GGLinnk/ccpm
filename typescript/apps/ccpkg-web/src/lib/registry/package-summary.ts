import type { Origin } from './origin.js';
import type { OriginSource } from './origin-source.js';

/** Compact entry of the package list, carrying the latest version's origin when known. */
export interface PackageSummary {
	name: string;
	origin?: Origin;
	source?: OriginSource;
}
