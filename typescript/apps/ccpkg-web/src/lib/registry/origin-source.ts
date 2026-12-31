/** Upstream coordinates carried by rebuilt packages when the registry knows them. */
export interface OriginSource {
	git?: string;
	rev?: string;
}
