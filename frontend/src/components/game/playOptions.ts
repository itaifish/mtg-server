import { LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { mapGameStateToZones } from '@/types/game3d';
import type { CardData } from '@/types/game3d';
import { activatedAbilityLabel } from '@/utils/keywordAbilityLabel';
import { makeAffordabilityCheck } from '@/utils/affordability';
import type { PurposeOf } from '@/utils/affordability';
import { possibleCosts } from '@/utils/manaPayment';
import { EMPTY_POOL } from './ManaPoolDisplay';

const VERBS = {
  [LegalActionType.PLAY_LAND]: 'Play',
  [LegalActionType.CAST_SPELL]: 'Cast',
  [LegalActionType.ACTIVATE_ABILITY]: 'Use',
} as const satisfies Partial<Record<LegalActionType, string>>;

export type PlayKind = keyof typeof VERBS;

const PLAY_KINDS: ReadonlySet<LegalActionType> = new Set(Object.keys(VERBS) as PlayKind[]);

export interface PlayOption {
  action: LegalAction;
  kind: PlayKind;
  card: CardData | undefined;
  label: string;
  /**
   * False when the mana pool and untapped sources look too small for the
   * cost, for every lower cost that some targets give, and for every
   * alternative cost the server lists. The check is a
   * guess, so the option stays clickable and only looks dimmed.
   */
  affordable: boolean;
  /** How many identical cards this one button stands for. */
  copies: number;
}

/**
 * The mana a play costs. A spell with no cost on its action costs what the
 * card says. An ability with no cost on its action costs no mana: Street
 * Wraith cycles for 2 life, and the {3}{B}{B} on the card is for casting it.
 * CR 305.1: playing a land costs no mana, even when the card is a modal
 * double-faced card whose front face is a spell with a mana cost.
 */
function playCost(kind: PlayKind, action: LegalAction, card: CardData | undefined): string[] {
  if (kind === LegalActionType.PLAY_LAND) return [];
  if (action.manaCost) return action.manaCost;
  return kind === LegalActionType.ACTIVATE_ABILITY ? [] : card?.manaCost ?? [];
}

export const NOT_ENOUGH_MANA = 'You may not have enough untapped mana for this yet.';

const FROM_YOUR_GRAVEYARD = 'from your graveyard';
const FROM_A_GRAVEYARD = 'from a graveyard';
const FROM_EXILE = 'from exile';

interface KnownCards {
  cards: Map<number, CardData>;
  inHand: ReadonlySet<number>;
  /** CR 601.2a, 305.1: where a card played from outside the hand is, in words for its button. */
  zoneNote: Map<number, string>;
}

function cardsById(state: GetGameStateResponse, playerId: string): KnownCards {
  const zones = mapGameStateToZones(state, playerId);
  const all = [...zones.hand, ...zones.battlefield, ...zones.graveyard, ...zones.exile];
  const zoneNote = new Map<number, string>([
    ...zones.opponentGraveyard.map((card): [number, string] => [card.objectId, FROM_A_GRAVEYARD]),
    ...zones.myGraveyard.map((card): [number, string] => [card.objectId, FROM_YOUR_GRAVEYARD]),
    ...zones.exile.map((card): [number, string] => [card.objectId, FROM_EXILE]),
  ]);
  return {
    cards: new Map(all.map((card) => [card.objectId, card])),
    inHand: new Set(zones.hand.map((card) => card.objectId)),
    zoneNote,
  };
}

/**
 * Two copies of a card in hand make the same play, so they share a button.
 * That holds for an ability of a card in hand, such as cycling, too. The
 * abilities of permanents keep a button each, because tapping one land is
 * not the same as tapping the other.
 */
function mergeCopies(inHand: ReadonlySet<number>) {
  const mergeable = (option: PlayOption) =>
    option.kind !== LegalActionType.ACTIVATE_ABILITY || inHand.has(option.action.objectId!);
  return (options: PlayOption[], option: PlayOption): PlayOption[] => {
    const same = options.find((existing) => existing.label === option.label
      && existing.kind === option.kind
      && mergeable(existing)
      && mergeable(option));
    if (same) {
      same.copies += 1;
      return options;
    }
    return [...options, option];
  };
}

/**
 * The plays the player can start, one button each, with the affordable ones
 * first. CR 106.6: mana with a spending restriction counts toward a play
 * only when `purposeOf` says it can pay for that play.
 */
export function playOptions(
  state: GetGameStateResponse,
  legalActions: readonly LegalAction[],
  playerId: string,
  purposeOf?: PurposeOf,
): PlayOption[] {
  const { cards, inHand, zoneNote } = cardsById(state, playerId);
  const me = state.players.find((player) => player.playerId === playerId);
  const isAffordable = makeAffordabilityCheck(me?.manaPool ?? EMPTY_POOL, legalActions, me?.lifeTotal, purposeOf);
  return legalActions
    .filter((action) => PLAY_KINDS.has(action.actionType) && action.objectId != null)
    .map((action) => {
      const kind = action.actionType as PlayKind;
      const card = cards.get(action.objectId!);
      const name = card?.name ?? `card ${action.objectId}`;
      const verb = VERBS[kind];
      const label = kind === LegalActionType.ACTIVATE_ABILITY && action.description
        ? activatedAbilityLabel(name, action.description, (action.manaCost ?? []).length > 0)
        : [verb, name, zoneNote.get(action.objectId!)].filter(Boolean).join(' ');
      const cost = playCost(kind, action, card);
      const alternatives = (action.alternativeCosts ?? []).map((alternative) => alternative.manaCost);
      const affordable = [...possibleCosts(cost, action.targetCosts), ...alternatives]
        .some((possible) => isAffordable(possible, action));
      return { action, kind, card, label, affordable, copies: 1 };
    })
    .reduce<PlayOption[]>(mergeCopies(inHand), [])
    .sort((a, b) => Number(b.affordable) - Number(a.affordable));
}

export function optionCost(option: PlayOption): string[] {
  return playCost(option.kind, option.action, option.card);
}

/** CR 601.2f: the server's sentence about a cost that only some targets give. */
export function targetCostNote(option: PlayOption): string | undefined {
  return option.kind === LegalActionType.CAST_SPELL ? option.action.description : undefined;
}
