/** CDK names an asset by the SHA-256 of its content, written as 64 hex digits. */
const ASSET_HASH = /[0-9a-f]{64}/g;
export const ASSET_HASH_PLACEHOLDER = '<asset-hash>';

/**
 * A publish command names its target as `<asset hash>:<account>-<region>-<8 hex digits>`.
 * The 8 digits hash the publish destination, and the destination contains the asset hash.
 */
const DESTINATION_HASH = new RegExp(
	`(${ASSET_HASH_PLACEHOLDER}:\\d{12}-[a-z0-9-]+?)-[0-9a-f]{8}\\b`,
	'g',
);
export const DESTINATION_HASH_PLACEHOLDER = '<destination-hash>';

/**
 * Replaces every asset hash in a synthesized template with a placeholder.
 *
 * The image asset hash covers the server source and the generated SDK. It differs between a
 * fresh clone and a tree where `./gradlew assemble` ran, and it moves with every server change,
 * so a snapshot that pins it fails in the pipeline's Synth step.
 */
export function maskAssetHashes<T>(template: T): T {
	const masked = JSON.stringify(template)
		.replace(ASSET_HASH, ASSET_HASH_PLACEHOLDER)
		.replace(DESTINATION_HASH, `$1-${DESTINATION_HASH_PLACEHOLDER}`);
	return JSON.parse(masked);
}
