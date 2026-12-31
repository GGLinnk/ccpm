/** A request the registry did not finish answering within its time limit. */
export class RegistryTimeoutError extends Error {
	override readonly name = 'RegistryTimeoutError';
	readonly path: string;
	readonly limitMs: number;

	constructor(path: string, limitMs: number, cause: unknown) {
		super(`the registry did not finish answering ${path} within ${limitMs} ms`, { cause });
		this.path = path;
		this.limitMs = limitMs;
	}
}
