import { isRegistryOnline } from '#lib/registry/api.js';
import { canonicalUrl } from '#lib/registry/address.js';
import type { LayoutServerLoad } from './$types';

export const load: LayoutServerLoad = async () => {
	return {
		canonicalUrl: canonicalUrl(),
		serverOnline: await isRegistryOnline()
	};
};
