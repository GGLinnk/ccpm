import { RegistryShapeError } from '../errors/shape.js';
import type { LeaveOut } from './read-part.js';

/** Most left out parts one log line names, so that an answer cannot flood the log. */
const NAMED_PARTS_LIMIT = 10;

/**
 * Reads a list answer entry by entry, so that one unreadable entry does not cost the others.
 * @remarks
 * What is left out is logged by its place in the answer, never by its content.
 * @throws {@link RegistryShapeError} when the answer is no list, or none of its entries can be read.
 */
export const readList = <Entry>(
	path: string,
	sent: unknown,
	readEntry: (sent: unknown, leaveOut: LeaveOut) => Entry | undefined
): Entry[] => {
	if (!Array.isArray(sent)) throw new RegistryShapeError(path);
	const leftOut: string[] = [];
	const entries = sent.flatMap((sentEntry, index) => {
		const entry = readEntry(sentEntry, (part) => leftOut.push(`entry ${index}: ${part}`));
		return entry === undefined ? [] : [entry];
	});
	if (leftOut.length > 0) {
		const unnamed = leftOut.length - NAMED_PARTS_LIMIT;
		const others = unnamed > 0 ? `, and ${unnamed} more` : '';
		const named = leftOut.slice(0, NAMED_PARTS_LIMIT).join('; ');
		console.warn(`left out of the registry answer for ${path}: ${named}${others}`);
	}
	if (sent.length > 0 && entries.length === 0) throw new RegistryShapeError(path);
	return entries;
};
