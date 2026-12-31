import * as v from 'valibot';
import { MAX_REVISION_LENGTH } from '../payload/limits.js';
import { readOptionalPart, type LeaveOut } from '../payload/read-part.js';
import { boundedText } from '../payload/text.js';
import { repositoryAddressSchema } from './repository-address.js';

/** Upstream coordinates carried by rebuilt packages when the registry knows them. */
export interface OriginSource {
	git?: string;
	rev?: string;
}

const sentSource = v.object({ git: v.optional(v.unknown()), rev: v.optional(v.unknown()) });

/** The coordinates a page can use, among those the registry sent. */
export const readOriginSource = (sent: unknown, leaveOut: LeaveOut): OriginSource | undefined => {
	const source = readOptionalPart(sentSource, sent, leaveOut, 'source');
	const git = readOptionalPart(repositoryAddressSchema, source?.git, leaveOut, 'source.git');
	const rev = readOptionalPart(boundedText(MAX_REVISION_LENGTH), source?.rev, leaveOut, 'source.rev');
	return git === undefined && rev === undefined ? undefined : { git, rev };
};
