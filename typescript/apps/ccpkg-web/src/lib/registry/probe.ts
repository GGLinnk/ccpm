/** Same-origin route reporting whether the registry answers. */
const HEALTH_ROUTE = '/api/health';

/** Whether the registry answers, as the frontend's server reports it to the browser. */
export const probeRegistry = async (): Promise<boolean> => {
	try {
		const response = await fetch(HEALTH_ROUTE);
		return response.ok && (await response.json()).online === true;
	} catch {
		return false;
	}
};
