import { expect, spyOn } from 'bun:test';

type FetchAnswer = (input: unknown, init?: RequestInit) => Promise<Response>;

/** Has `response` answer every `fetch` until the mocks are restored. */
export const answerFetch = (response: FetchAnswer) =>
	spyOn(globalThis, 'fetch').mockImplementation(Object.assign(response, { preconnect: fetch.preconnect }));

/** What a request that has to fail failed with. */
export const failureOf = (request: Promise<unknown>): Promise<unknown> =>
	request.then(
		() => expect.unreachable('the request succeeded'),
		(failure) => failure
	);

/** An answer that only ends when the request is given up on. */
export const silence = (init?: RequestInit): Promise<Response> =>
	new Promise((_, reject) => {
		init?.signal?.addEventListener('abort', () => reject(init.signal?.reason));
	});
