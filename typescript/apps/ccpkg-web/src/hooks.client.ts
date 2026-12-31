import type { HandleClientError } from '@sveltejs/kit/hooks';
import { localizedError } from '#lib/errors/localized-error.js';

/** Words an error met in the browser, and logs one nothing expected. */
export const handleError: HandleClientError = (caught) => {
	// A hook of the application's own replaces the one that logs.
	if (caught.kind === 'unknown') console.error(caught.error);
	return localizedError(caught);
};
