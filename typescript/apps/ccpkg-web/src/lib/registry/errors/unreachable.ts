/** A request the registry never answered. */
export class RegistryUnreachableError extends Error {
	override readonly name = 'RegistryUnreachableError';
	readonly path: string;

	constructor(path: string, cause: unknown) {
		super(`no answer from the registry for ${path}`, { cause });
		this.path = path;
	}
}
