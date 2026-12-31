import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';

const APPLICATION_DIRECTORY = fileURLToPath(new URL('../..', import.meta.url));
const LOOPBACK = '127.0.0.1';

/** The frontend served in this process by the Vite development server. */
export interface AppServer {
	/** Address of the home page, with a trailing slash. */
	readonly url: string;
	close(): Promise<void>;
}

/** Serves the application against the registry at `registryUrl`. */
export const startAppServer = async (registryUrl: string): Promise<AppServer> => {
	process.env.CCPKG_SERVER = registryUrl;
	const server = await createServer({
		root: APPLICATION_DIRECTORY,
		server: { host: LOOPBACK },
		logLevel: 'error'
	});
	await server.listen();
	const url = server.resolvedUrls?.local[0];
	if (url === undefined) {
		await server.close();
		throw new Error('the Vite server reports no local address');
	}
	return { url, close: () => server.close() };
};
