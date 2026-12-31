import * as v from 'valibot';
import { MAX_REPOSITORY_ADDRESS_LENGTH } from '../payload/limits.js';
import { boundedText } from '../payload/text.js';

/** Protocols of an address a page may link to. */
const WEB_PROTOCOLS = ['http:', 'https:'];

/**
 * A repository address a page may link to.
 * @remarks
 * Any other protocol can run a script in the page that follows the link.
 */
export const repositoryAddressSchema = v.pipe(
	boundedText(MAX_REPOSITORY_ADDRESS_LENGTH),
	v.check((address) => WEB_PROTOCOLS.includes(URL.parse(address)?.protocol ?? ''))
);
