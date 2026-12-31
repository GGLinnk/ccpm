import { fetchPackages } from '#lib/registry/api.js';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = async () => {
	try {
		return { packages: await fetchPackages(), listFailed: false };
	} catch (error) {
		// The page learns that the list failed and nothing more: the cause stays in the server log.
		console.error(error);
		return { packages: [], listFailed: true };
	}
};
