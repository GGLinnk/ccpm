/** A JSON answer of the registry that does not hold what its route sends. */
export class RegistryShapeError extends Error {
	override readonly name = 'RegistryShapeError';
	readonly path: string;

	constructor(path: string) {
		super(`unexpected content in the answer of the registry for ${path}`);
		this.path = path;
	}
}
