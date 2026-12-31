/** A successful answer of the registry whose body cannot be read as JSON. */
export class RegistryPayloadError extends Error {
	override readonly name = 'RegistryPayloadError';
	readonly path: string;

	constructor(path: string, cause: unknown) {
		super(`unreadable answer from the registry for ${path}`, { cause });
		this.path = path;
	}
}
