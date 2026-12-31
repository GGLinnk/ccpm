import { error } from '@sveltejs/kit';
import { NOT_FOUND_STATUS } from '#lib/errors/not-found-status.js';
import * as m from '#lib/paraglide/messages.js';
import { fetchPackageRecords } from '#lib/registry/api.js';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = async ({ params }) => {
	const records = await fetchPackageRecords(params.name);
	if (records.length === 0) {
		throw error(NOT_FOUND_STATUS, m.package_not_found({ name: params.name }));
	}
	return { name: params.name, records };
};
