import type { CaughtError } from '@sveltejs/kit/hooks';
import * as m from '#lib/paraglide/messages.js';
import { NOT_FOUND_STATUS } from './not-found-status.js';

/**
 * The locale's words for an error the application did not word itself.
 * @remarks
 * SvelteKit words its own errors in English.
 * An error the application raised keeps its message.
 */
export const localizedError = (caught: CaughtError): { message: string } | undefined => {
	if (caught.kind === 'app') return undefined;
	const missing = caught.kind === 'framework' && caught.error.status === NOT_FOUND_STATUS;
	return { message: missing ? m.page_not_found() : m.unexpected_error() };
};
