import type { AppServer } from './app-server.js';

/** Requests a path of the application the way an English-speaking browser does. */
export const requestPage = async (app: AppServer, path: string) => {
	const response = await fetch(new URL(path, app.url), { headers: { 'accept-language': 'en' } });
	return { status: response.status, headers: response.headers, html: await response.text() };
};
