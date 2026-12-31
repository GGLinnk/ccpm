import * as v from 'valibot';

/** Records that a part of an answer is left out, by the path of that part. */
export type LeaveOut = (part: string) => void;

/**
 * What `schema` makes of a value the registry sent, or `undefined` once the value is left out.
 * @param part - Name of the value, when the failing path inside it does not say enough.
 */
export const readPart = <const Schema extends v.GenericSchema>(
	schema: Schema,
	sent: unknown,
	leaveOut: LeaveOut,
	part?: string
): v.InferOutput<Schema> | undefined => {
	const read = v.safeParse(schema, sent, { abortEarly: true });
	if (read.success) return read.output;
	leaveOut(part ?? v.getDotPath(read.issues[0]) ?? 'the whole entry');
	return undefined;
};

/** {@link readPart} for a part an entry may do without: nothing sent is nothing left out. */
export const readOptionalPart = <const Schema extends v.GenericSchema>(
	schema: Schema,
	sent: unknown,
	leaveOut: LeaveOut,
	part: string
): v.InferOutput<Schema> | undefined =>
	sent === undefined || sent === null ? undefined : readPart(schema, sent, leaveOut, part);
