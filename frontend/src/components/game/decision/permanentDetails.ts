import type { SpellTarget } from '@/types/actions';
import type { GetGameStateResponse, PermanentInfo } from '@/types/api';
import { counterLabels } from '@/utils/counterLabel';

const TAPPED_DETAIL = 'tapped';
const UNTAPPED_DETAIL = 'untapped';
const DAMAGE_SUFFIX = ' damage';
const NO_DAMAGE = 0;

function permanentOf(target: SpellTarget, gameState: GetGameStateResponse | null): PermanentInfo | undefined {
  if ('player' in target) return undefined;
  return gameState?.battlefield?.find((candidate) => candidate.objectId === target.object.objectId);
}

function detailsOf(permanent: PermanentInfo): string[] {
  const damage = permanent.damageMarked > NO_DAMAGE ? [`${permanent.damageMarked}${DAMAGE_SUFFIX}`] : [];
  return [permanent.tapped ? TAPPED_DETAIL : UNTAPPED_DETAIL, ...counterLabels(permanent.counters), ...damage];
}

/**
 * The tapped state, counters and damage of each permanent among the choices
 * that shares its name and controller with another choice, so two Grizzly
 * Bears of one player read apart. Any other choice has none.
 */
export function permanentDetails(
  targets: readonly SpellTarget[],
  gameState: GetGameStateResponse | null,
): string[][] {
  const permanents = targets.map((target) => permanentOf(target, gameState));
  return permanents.map((permanent, index) => {
    if (!permanent) return [];
    const shared = permanents.some((other, otherIndex) => otherIndex !== index
      && other?.name === permanent.name
      && other.controller === permanent.controller);
    return shared ? detailsOf(permanent) : [];
  });
}
