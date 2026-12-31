import * as v from 'valibot';
import { dependencySchema, type Dependency } from './dependency.js';
import {
	MAX_CHECKSUM_LENGTH,
	MAX_LINKER_NAME_LENGTH,
	MAX_PACKAGE_NAME_LENGTH,
	MAX_VERSION_LENGTH
} from '../payload/limits.js';
import { readPart, type LeaveOut } from '../payload/read-part.js';
import { boundedText } from '../payload/text.js';
import { readProvenance, type Provenance } from './provenance.js';

/** One newline-delimited record from the sparse index. */
export interface PackageRecord extends Provenance {
	name: string;
	vers: string;
	deps: Dependency[];
	cksum: string;
	links?: string;
	yanked: boolean;
}

const sentRecord = v.object({
	name: boundedText(MAX_PACKAGE_NAME_LENGTH),
	vers: boundedText(MAX_VERSION_LENGTH),
	deps: v.optional(v.array(dependencySchema), []),
	cksum: boundedText(MAX_CHECKSUM_LENGTH),
	links: v.nullish(boundedText(MAX_LINKER_NAME_LENGTH)),
	yanked: v.optional(v.boolean(), false),
	origin: v.optional(v.unknown()),
	source: v.optional(v.unknown())
});

/** A record from what the registry sent, or `undefined` once it is left out. */
export const readPackageRecord = (sent: unknown, leaveOut: LeaveOut): PackageRecord | undefined => {
	const record = readPart(sentRecord, sent, leaveOut);
	if (record === undefined) return undefined;
	const { origin, source, links, ...fields } = record;
	return { ...fields, links: links ?? undefined, ...readProvenance({ origin, source }, leaveOut) };
};
