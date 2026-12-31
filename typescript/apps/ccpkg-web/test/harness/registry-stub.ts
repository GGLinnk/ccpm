const LOOPBACK = '127.0.0.1';
const BAD_REQUEST = 400;
const UNAVAILABLE = 503;
const SERVER_ERROR = 500;
const NOT_FOUND = 404;

/** How the stub answers a request for packages or for records. */
export type Answer = 'data' | 'status' | 'garbled' | 'silent';

/** A registry serving packages on a local port. */
export interface RegistryStub {
	readonly url: string;
	/** Whether the health check succeeds. */
	healthy: boolean;
	list: Answer;
	records: Answer;
	/** Entries of the package list, as sent. */
	packages: unknown[];
	/** Records of the packages a test describes itself, as sent. */
	readonly published: Map<string, unknown[]>;
	stop(): Promise<void>;
}

/** Repository of the rebuilt package, the target of its card's second link. */
export const REBUILT_REPOSITORY = 'https://git.example.test/zlib.git';

// The bare string is the list entry `ccpkg-server` sends.
const PACKAGES: unknown[] = [
	'bzip2',
	{ name: 'curl', origin: 'archive' },
	{ name: 'zlib', origin: 'rebuild', source: { git: REBUILT_REPOSITORY } }
];

/** The names `ccpkg-server` takes, read from the path without decoding. */
const REGISTRY_NAME = /^(?![.-])[A-Za-z0-9@._+-]+$/;

/** A complete record of one version, with `parts` overriding its fields. */
export const record = (name: string, parts: Record<string, unknown> = {}) => ({
	name,
	vers: '1.3.1',
	deps: [],
	cksum: '0'.repeat(64),
	yanked: false,
	...parts
});

const isListed = (entries: unknown[], name: string): boolean =>
	entries.some((entry) => entry === name || (entry as { name?: unknown } | null)?.name === name);

/** The answer standing in for the data when `answer` is a failure. */
const failure = (answer: Exclude<Answer, 'data'>): Response | Promise<Response> => {
	if (answer === 'status') return new Response('broken', { status: SERVER_ERROR });
	if (answer === 'garbled') return new Response('<not json>');
	// Never settles: the connection stays open without an answer.
	return new Promise<Response>(() => {});
};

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
				return stub.list === 'data' ? Response.json(stub.packages) : failure(stub.list);
			}
			// Like `ccpkg-server`, an unpublished package has an empty list of records.
			const name = /^\/api\/v1\/packages\/([^/]+)$/.exec(pathname)?.[1];
			if (name !== undefined) {
				if (!REGISTRY_NAME.test(name)) return new Response('refused name', { status: BAD_REQUEST });
				if (stub.records !== 'data') return failure(stub.records);
				const described = stub.published.get(name);
				return Response.json(described ?? (isListed(stub.packages, name) ? [record(name)] : []));
			}
			return new Response('not found', { status: NOT_FOUND });
		}
	});
	const stub: RegistryStub = {
		url: `http://${LOOPBACK}:${server.port}`,
		healthy: true,
		list: 'data',
		records: 'data',
		packages: [...PACKAGES],
		published: new Map(),
		stop: () => server.stop(true)
	};
	return stub;
};
