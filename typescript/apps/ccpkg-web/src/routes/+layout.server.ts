import { isRegistryOnline } from '$lib/api';
import { canonicalUrl } from '$lib/registry';
import type { LayoutServerLoad } from './$types';

export const load: LayoutServerLoad = async () => {
	return {
		canonicalUrl: canonicalUrl(),
		serverOnline: await isRegistryOnline()
	};
};
