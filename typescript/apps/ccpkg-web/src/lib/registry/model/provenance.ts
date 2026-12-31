import { originSchema, type Origin } from './origin.js';
import { readOriginSource, type OriginSource } from './origin-source.js';
import { readOptionalPart, type LeaveOut } from '../payload/read-part.js';

/** Where a package version comes from, as far as the registry says and the frontend knows it. */
export interface Provenance {
	origin?: Origin;
	source?: OriginSource;
}

/** The provenance in an entry: an origin or a coordinate the frontend does not know is left out. */
export const readProvenance = (
	sent: { origin?: unknown; source?: unknown },
	leaveOut: LeaveOut
): Provenance => ({
	origin: readOptionalPart(originSchema, sent.origin, leaveOut, 'origin'),
	source: readOriginSource(sent.source, leaveOut)
});
