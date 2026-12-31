/**
 * Longest text the frontend takes from each field of a registry answer, in UTF-16 units.
 * @remarks
 * A text never has more units than bytes, so nothing `ccpkg-server` accepts is over a bound.
 */

/** `MAX_REGISTRY_NAME_BYTES` of the registry, which also bounds a linker name. */
export const MAX_PACKAGE_NAME_LENGTH = 128;
/** A linker name. */
export const MAX_LINKER_NAME_LENGTH = MAX_PACKAGE_NAME_LENGTH;
/** `MAX_VERSION_BYTES` of the registry. */
export const MAX_VERSION_LENGTH = 64;
/** `MAX_REQUIREMENT_BYTES` of the registry. */
export const MAX_REQUIREMENT_LENGTH = 128;
/** A SHA-256 digest written in hexadecimal. */
export const MAX_CHECKSUM_LENGTH = 64;
/** A web address of a repository. */
export const MAX_REPOSITORY_ADDRESS_LENGTH = 2048;
/** A commit hash, a tag or a branch name. */
export const MAX_REVISION_LENGTH = 255;
