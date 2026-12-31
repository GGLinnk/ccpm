import { error } from '@sveltejs/kit';
import { fetchPackageRecords } from '#lib/registry/api.js';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = async ({ params }) => {
	const records = await fetchPackageRecords(params.name);
	if (records.length === 0) {
		throw error(404, `no package named "${params.name}"`);
	}
	return { name: params.name, records };
};
