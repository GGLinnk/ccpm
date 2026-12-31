import * as v from 'valibot';
import { MAX_PACKAGE_NAME_LENGTH } from '../payload/limits.js';
import { readPart, type LeaveOut } from '../payload/read-part.js';
import { boundedText } from '../payload/text.js';
import { readProvenance, type Provenance } from './provenance.js';

/** Compact entry of the package list, carrying the latest version's origin when known. */
export interface PackageSummary extends Provenance {
	name: string;
}

const sentSummary = v.object({
	name: boundedText(MAX_PACKAGE_NAME_LENGTH),
	origin: v.optional(v.unknown()),
	source: v.optional(v.unknown())
});

/**
 * A summary from a list entry, or `undefined` once it is left out.
 * @remarks
 * The registry sends bare names, or summaries that also carry an origin.
 */
export const readPackageSummary = (sent: unknown, leaveOut: LeaveOut): PackageSummary | undefined => {
	const summary = readPart(sentSummary, typeof sent === 'string' ? { name: sent } : sent, leaveOut);
	return summary && { name: summary.name, ...readProvenance(summary, leaveOut) };
};
