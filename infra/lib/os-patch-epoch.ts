/** Index one past the date in an ISO-8601 timestamp: `2026-11-30T15:00:00.000Z` -> `2026-11-30`. */
const ISO_DATE_END = 10;
const MS_PER_DAY = 24 * 60 * 60 * 1000;
const DAYS_PER_WEEK = 7;
/** `Date.getUTCDay()` value for Monday, the day the epoch rolls over. */
const UTC_MONDAY = 1;

/** Name of the Dockerfile `ARG` the epoch is passed in as. */
export const OS_PATCH_EPOCH_BUILD_ARG = 'PATCH_EPOCH';

/**
 * The current OS patch epoch: the UTC date of this week's Monday, as `YYYY-MM-DD`.
 *
 * `ContainerImage.fromAsset` hashes the build context plus the build args, so an unchanged
 * tree produces an asset tag that already exists in ECR, cdk-assets skips the build and push,
 * and the Dockerfile's `apt-get upgrade` never re-runs. Feeding this value in as a build arg
 * gives the hash something that moves on its own, so the image is genuinely rebuilt against
 * the current Debian packages once a week.
 *
 * Weekly rather than monthly because Mirador flags a running image as soon as Debian ships a
 * fix and dates the SLA from the advisory: the image built 2026-11-02 was flagged out of SLA on
 * 2026-11-24 and would have run unpatched until the next monthly rebuild on 2026-12-02.
 */
export function currentOsPatchEpoch(now: Date = new Date()): string {
	const daysSinceMonday = (now.getUTCDay() - UTC_MONDAY + DAYS_PER_WEEK) % DAYS_PER_WEEK;
	const monday = new Date(now.getTime() - daysSinceMonday * MS_PER_DAY);
	return monday.toISOString().slice(0, ISO_DATE_END);
}
