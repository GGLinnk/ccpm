/** Same-origin route reporting whether the registry answers. */
const HEALTH_ROUTE = '/api/health';

/** Time the frontend's server has to answer, above the time it gives the registry's health check. */
const PROBE_LIMIT_MS = 10_000;

/** Whether the registry answers, as the frontend's server reports it to the browser. */
export const probeRegistry = async (limitMs = PROBE_LIMIT_MS): Promise<boolean> => {
	let response: Response;
	try {
		response = await fetch(HEALTH_ROUTE, { signal: AbortSignal.timeout(limitMs) });
	} catch (cause) {
		console.warn(`no answer from ${HEALTH_ROUTE}`, cause);
		return false;
	}
	if (!response.ok) {
		console.warn(`${HEALTH_ROUTE} answered ${response.status}`);
		return false;
	}
	try {
		return (await response.json()).online === true;
	} catch (cause) {
		console.warn(`unreadable answer from ${HEALTH_ROUTE}`, cause);
		return false;
	}
};
