const NO_TARGETS = 0;
const ONE_TARGET = 1;

/**
 * CR 601.2c: how many of `total` targets the player must choose. `fewest`
 * comes from the server for "up to" and "one or two targets", and is absent
 * when every target is required.
 */
export function fewestTargetsFor(total: number, fewest: number | undefined): number {
  if (fewest === undefined) return total;
  return Math.max(NO_TARGETS, Math.min(fewest, total));
}

/** The line under the heading of the target step, with the count chosen so far. */
export function targetCountHint(chosen: number, fewest: number, total: number): string {
  const count = `(${chosen}/${total})`;
  if (fewest >= total) return `Pick a target below or click it on the table ${count}.`;
  const least = fewest === NO_TARGETS ? 'You can also choose none.' : `Choose at least ${fewest}.`;
  if (total === ONE_TARGET) return `Pick up to 1 target below or click it on the table ${count}. ${least}`;
  return `Pick up to ${total} targets below or click them on the table ${count}. ${least}`;
}
