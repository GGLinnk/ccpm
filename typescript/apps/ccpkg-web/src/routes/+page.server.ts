import { fetchPackages } from '#lib/registry/api.js';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = async () => {
	try {
		return { packages: await fetchPackages(), error: null };
	} catch (error) {
		return { packages: [], error: (error as Error).message };
	}
};
