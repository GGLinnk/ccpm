import * as v from 'valibot';
import { MAX_PACKAGE_NAME_LENGTH, MAX_REQUIREMENT_LENGTH } from '../payload/limits.js';
import { boundedText } from '../payload/text.js';

/** A dependency as the registry sends it. */
export const dependencySchema = v.object({
	name: boundedText(MAX_PACKAGE_NAME_LENGTH),
	req: boundedText(MAX_REQUIREMENT_LENGTH)
});

/** A dependency of one published version. */
export type Dependency = v.InferOutput<typeof dependencySchema>;
