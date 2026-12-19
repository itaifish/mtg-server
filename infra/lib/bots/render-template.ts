const PLACEHOLDER = /@@([A-Z0-9_]+)@@/g;

/**
 * Replaces every `@@NAME@@` in `template` with `values[NAME]`.
 *
 * A placeholder with no value throws, so a host never boots a script that still names
 * `@@BUCKET@@` instead of the bucket.
 */
export function renderTemplate(
	template: string,
	values: Readonly<Record<string, string | number>>,
	source: string,
): string {
	return template.replace(PLACEHOLDER, (_match, name: string) => {
		if (!Object.hasOwn(values, name)) {
			throw new Error(`${source} uses @@${name}@@, which has no value.`);
		}
		return String(values[name]);
	});
}
