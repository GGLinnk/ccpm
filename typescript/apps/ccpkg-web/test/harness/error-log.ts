import { spyOn } from 'bun:test';

/** The server's error log, held back while it is recorded. */
export interface ErrorLog {
	text(): string;
	restore(): void;
}

/** Starts recording what the server writes to its error log. */
export const recordErrorLog = (): ErrorLog => {
	const spy = spyOn(console, 'error').mockImplementation(() => {});
	return {
		text: () => spy.mock.calls.map((call) => Bun.inspect(call)).join('\n'),
		restore: () => spy.mockRestore()
	};
};
