const LOOPBACK = '127.0.0.1';
const BAD_REQUEST = 400;
const UNAVAILABLE = 503;
const SERVER_ERROR = 500;
const NOT_FOUND = 404;

/** How the stub answers the package list. */
export type ListAnswer = 'packages' | 'status' | 'garbled';

/** A registry serving fixed packages on a local port. */
export interface RegistryStub {
	readonly url: string;
	/** Whether the health check succeeds. */
	healthy: boolean;
	list: ListAnswer;
	stop(): Promise<void>;
}

/** Repository of the rebuilt package, the target of its card's second link. */
export const REBUILT_REPOSITORY = 'https://git.example.test/zlib.git';

// The bare string is the list entry `ccpkg-server` sends.
const PACKAGES = [
	'bzip2',
	{ name: 'curl', origin: 'archive' },
	{ name: 'zlib', origin: 'rebuild', source: { git: REBUILT_REPOSITORY } }
];

/** The names `ccpkg-server` takes, read from the path without decoding. */
const REGISTRY_NAME = /^(?![.-])[A-Za-z0-9@._+-]+$/;

const record = (name: string) => ({
	name,
	vers: '1.3.1',
	deps: [],
	cksum: '0'.repeat(64),
	yanked: false
});

const isPublished = (name: string): boolean =>
	PACKAGES.some((entry) => (typeof entry === 'string' ? entry : entry.name) === name);

/** Starts a healthy stub listing its packages. */
export const startRegistryStub = (): RegistryStub => {
	const server = Bun.serve({
		hostname: LOOPBACK,
		port: 0,
		fetch: (request) => {
			const { pathname } = new URL(request.url);
			if (pathname === '/health') {
				return stub.healthy ? new Response('ok') : new Response('down', { status: UNAVAILABLE });
			}
			if (pathname === '/api/v1/packages') {
				if (stub.list === 'status') return new Response('broken', { status: SERVER_ERROR });
				if (stub.list === 'garbled') return new Response('<not json>');
				return Response.json(PACKAGES);
			}
			// Like `ccpkg-server`, an unpublished package has an empty list of records.
			const name = /^\/api\/v1\/packages\/([^/]+)$/.exec(pathname)?.[1];
			if (name !== undefined) {
				if (!REGISTRY_NAME.test(name)) return new Response('refused name', { status: BAD_REQUEST });
				return Response.json(isPublished(name) ? [record(name)] : []);
			}
			return new Response('not found', { status: NOT_FOUND });
		}
	});
	const stub: RegistryStub = {
		url: `http://${LOOPBACK}:${server.port}`,
		healthy: true,
		list: 'packages',
		stop: () => server.stop(true)
	};
	return stub;
};
