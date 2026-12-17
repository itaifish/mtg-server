import type { BlockOption, BlockerEntry } from '@/types/models';
import { canBlockDespiteEvasion } from './blockEvasion';

const ONE_BLOCKER = 1;

interface Creature {
  objectId: number;
  keywords?: readonly string[];
}

export interface ShortBlock {
  attackerId: number;
  blockerCount: number;
  minimumBlockers: number;
}

function optionFor(attackerId: number, options: readonly BlockOption[]): BlockOption | undefined {
  return options.find((option) => option.attackerId === attackerId);
}

/** Whether enough creatures may block the attacker to meet its minimum. */
function canBeBlocked(option: BlockOption): boolean {
  return option.blockerIds.length >= option.minimumBlockers;
}

/**
 * The attackers `blocker` may block. With the server's `options` that is
 * exactly its list, leaving out an attacker too few creatures can block
 * together. Without them, a server older than the field, only flying and
 * reach are checked.
 */
export function blockableAttackers<A extends Creature>(
  blocker: Creature,
  attackers: readonly A[],
  options: readonly BlockOption[] | undefined,
): A[] {
  if (options === undefined) return attackers.filter((attacker) => canBlockDespiteEvasion(blocker, attacker));
  return attackers.filter((attacker) => {
    const option = optionFor(attacker.objectId, options);
    return option !== undefined && canBeBlocked(option) && option.blockerIds.includes(blocker.objectId);
  });
}

/** CR 509.1a, 509.1b: whether any attacker in the server's list can be legally blocked. */
export function canBlockAny(options: readonly BlockOption[]): boolean {
  return options.some((option) => option.blockerIds.length > 0 && canBeBlocked(option));
}

/** CR 509.1b: the fewest creatures that may block the attacker together. */
export function minimumBlockersFor(attackerId: number, options: readonly BlockOption[] | undefined): number {
  return (options && optionFor(attackerId, options)?.minimumBlockers) ?? ONE_BLOCKER;
}

/** CR 702.111b, 509.1b: the attackers that `blocks` block with some creatures but fewer than they need. */
export function shortBlocks(blocks: readonly BlockerEntry[], options: readonly BlockOption[] | undefined): ShortBlock[] {
  if (options === undefined) return [];
  return options.flatMap(({ attackerId, minimumBlockers }) => {
    const blockerCount = blocks.filter((block) => block.blockingId === attackerId).length;
    return blockerCount > 0 && blockerCount < minimumBlockers ? [{ attackerId, blockerCount, minimumBlockers }] : [];
  });
}
