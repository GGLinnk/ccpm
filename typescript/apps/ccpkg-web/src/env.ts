import { defineEnvVars } from '@sveltejs/kit/env';

/** Accepts an unset variable: SvelteKit refuses to start on one declared without a validator. */
const acceptUnset = (value: string | undefined): string | undefined => value;

/** Environment variables the server reads at run time. */
export const variables = defineEnvVars({
	CCPKG_SERVER: { schema: acceptUnset },
	CCPKG_URL: { schema: acceptUnset },
	CCPKG_REQUEST_TIMEOUT_MS: { schema: acceptUnset }
});
