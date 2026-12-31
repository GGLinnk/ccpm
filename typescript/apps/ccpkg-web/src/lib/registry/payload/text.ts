import * as v from 'valibot';

/** A text holding between one unit and `maximum`. */
export const boundedText = (maximum: number) => v.pipe(v.string(), v.nonEmpty(), v.maxLength(maximum));
