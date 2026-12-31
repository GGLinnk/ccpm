import * as v from 'valibot';

/** The ways a package version gets into the registry. */
export const originSchema = v.picklist(['archive', 'rebuild', 'manifest']);

/** How a package version got into the registry. */
export type Origin = v.InferOutput<typeof originSchema>;
