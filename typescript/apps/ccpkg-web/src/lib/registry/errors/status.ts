/** An answer of the registry carrying a status other than success. */
export class RegistryStatusError extends Error {
	override readonly name = 'RegistryStatusError';
	readonly path: string;
	readonly status: number;

	constructor(path: string, status: number) {
		super(`the registry answered ${status} for ${path}`);
		this.path = path;
		this.status = status;
	}
}
