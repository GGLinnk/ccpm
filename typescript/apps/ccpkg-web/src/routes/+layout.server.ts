import { isRegistryOnline } from '#lib/api.js';
import { canonicalUrl } from '#lib/registry.js';
import type { LayoutServerLoad } from './$types';

export const load: LayoutServerLoad = async () => {
	return {
		canonicalUrl: canonicalUrl(),
		serverOnline: await isRegistryOnline()
	};
};
