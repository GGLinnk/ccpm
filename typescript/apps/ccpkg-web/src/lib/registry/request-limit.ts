/** Time a registry request for packages or records is given when the deployment states none. */
export const DEFAULT_REQUEST_LIMIT_MS = 30_000;

/** Longest delay a timer takes. */
const LONGEST_TIMER_MS = 2_147_483_647;

/**
 * The time a registry request is given, from what `CCPKG_REQUEST_TIMEOUT_MS` states.
 * @remarks
 * A value that is no number of milliseconds is named in the log, and the default applies.
 */
export const requestLimitMs = (stated: string | undefined): number => {
	if (stated === undefined || stated === '') return DEFAULT_REQUEST_LIMIT_MS;
	const limit = Number(stated);
	if (Number.isInteger(limit) && limit > 0 && limit <= LONGEST_TIMER_MS) return limit;
	console.warn(
		`CCPKG_REQUEST_TIMEOUT_MS is ${JSON.stringify(stated)}, not a number of milliseconds: ` +
			`${DEFAULT_REQUEST_LIMIT_MS} applies`
	);
	return DEFAULT_REQUEST_LIMIT_MS;
};
