import { TargetKind } from '@/types/enums';
import type { SpellTarget } from '@/types/actions';
import type { GetGameStateResponse, PermanentInfo } from '@/types/api';
import type { TargetRequirement } from '@/types/models';
import { withRelatedOnly } from '@/utils/targetLegality';

/** The card type a permanent needs for each kind of target that names one. */
const CARD_TYPE_BY_KIND: Partial<Record<TargetKind, string>> = {
  [TargetKind.CREATURE]: 'Creature',
  [TargetKind.PLANESWALKER]: 'Planeswalker',
  [TargetKind.ARTIFACT]: 'Artifact',
  [TargetKind.ENCHANTMENT]: 'Enchantment',
  [TargetKind.LAND]: 'Land',
  [TargetKind.BATTLE]: 'Battle',
};

function permanentMatches(permanent: PermanentInfo, kinds: readonly TargetKind[]): boolean {
  if (kinds.includes(TargetKind.PERMANENT)) return true;
  return kinds.some((kind) => {
    const cardType = CARD_TYPE_BY_KIND[kind];
    return cardType !== undefined && (permanent.cardTypes ?? []).includes(cardType);
  });
}

const NONE_CHOSEN: readonly SpellTarget[] = [];

/**
 * What the player can choose for one target: the server's legal targets, or
 * everything of the right kinds when an older server sent none. CR 115.1,
 * 601.2c: a target that an earlier target in `chosen` restricts keeps only
 * the choices that go with that earlier target.
 */
export function candidatesFor(
  gameState: GetGameStateResponse,
  requirement: TargetRequirement,
  chosen: readonly SpellTarget[] = NONE_CHOSEN,
): SpellTarget[] {
  const candidates = requirement.legalTargets ?? targetCandidates(gameState, requirement.validKinds);
  return withRelatedOnly(candidates, requirement.relation, chosen);
}

/**
 * Everything on the table of the kinds a target slot accepts. One kind
 * stands for several rules, and hexproof and protection are not in it, so
 * the server can refuse a choice from this list.
 */
export function targetCandidates(gameState: GetGameStateResponse, kinds: readonly TargetKind[]): SpellTarget[] {
  const players: SpellTarget[] = kinds.includes(TargetKind.PLAYER)
    ? gameState.players.map((player) => ({ player: { playerId: player.playerId } }))
    : [];
  const permanents: SpellTarget[] = (gameState.battlefield ?? [])
    .filter((permanent) => permanentMatches(permanent, kinds))
    .map((permanent) => ({ object: { objectId: permanent.objectId } }));
  const spells: SpellTarget[] = kinds.includes(TargetKind.SPELL)
    ? (gameState.stack ?? [])
      .filter((entry) => entry.objectId !== undefined)
      .map((entry) => ({ object: { objectId: entry.objectId! } }))
    : [];
  return [...players, ...permanents, ...spells];
}
