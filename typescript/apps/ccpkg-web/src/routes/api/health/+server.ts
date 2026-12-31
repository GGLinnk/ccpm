import { isRegistryOnline } from '#lib/api.js';
import type { RequestHandler } from './$types';

/** Same-origin probe the browser polls to track registry availability. */
export const GET: RequestHandler = async () =>
	Response.json({ online: await isRegistryOnline() });
