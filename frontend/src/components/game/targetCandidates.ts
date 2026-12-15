import { TargetKind } from '@/types/enums';
import type { SpellTarget } from '@/types/actions';
import type { GetGameStateResponse, PermanentInfo } from '@/types/api';

/** The card type a permanent needs for each kind of target that names one. */
const CARD_TYPE_BY_KIND: Partial<Record<TargetKind, string>> = {
  [TargetKind.CREATURE]: 'Creature',
  [TargetKind.PLANESWALKER]: 'Planeswalker',
  [TargetKind.ARTIFACT]: 'Artifact',
  [TargetKind.ENCHANTMENT]: 'Enchantment',
  [TargetKind.LAND]: 'Land',
};

function permanentMatches(permanent: PermanentInfo, kinds: readonly TargetKind[]): boolean {
  if (kinds.includes(TargetKind.PERMANENT)) return true;
  return kinds.some((kind) => {
    const cardType = CARD_TYPE_BY_KIND[kind];
    return cardType !== undefined && (permanent.cardTypes ?? []).includes(cardType);
  });
}

/**
 * Everything on the table of the kinds a target slot accepts. The server
 * still checks each choice and answers an illegal one (a hexproof creature,
 * for example) with an error.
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
