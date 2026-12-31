import type { Handle, HandleServerError } from '@sveltejs/kit/hooks';
import { localizedError } from '#lib/errors/localized-error.js';
import { paraglideMiddleware } from '#lib/paraglide/server.js';
import { getTextDirection } from '#lib/paraglide/runtime.js';

/** Resolve the request locale and expose it to the document template. */
export const handle: Handle = ({ event, resolve }) =>
	paraglideMiddleware(event.request, ({ request, locale }) =>
		resolve(
			{ ...event, request },
			{
				transformPageChunk: ({ html }) =>
					html.replace('%lang%', locale).replace('%dir%', getTextDirection(locale))
			}
		)
	);

/** Words an error met while answering, and logs one nothing expected. */
export const handleError: HandleServerError = (caught) => {
	// A hook of the application's own replaces the one that logs.
	if (caught.kind === 'unknown') console.error(caught.error);
	if (caught.kind === 'validation') console.error(caught.issues);
	return localizedError(caught);
};
