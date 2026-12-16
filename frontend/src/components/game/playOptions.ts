import { LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { mapGameStateToZones } from '@/types/game3d';
import type { CardData } from '@/types/game3d';
import { abilityLabel } from '@/utils/abilityLabel';
import { makeAffordabilityCheck } from '@/utils/affordability';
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
   * cost, and for every lower cost that some targets give. The check ignores
   * spending restrictions, so the option stays clickable and only looks
   * dimmed.
   */
  affordable: boolean;
  /** How many identical cards this one button stands for. */
  copies: number;
}

/**
 * The mana a play costs. A spell with no cost on its action costs what the
 * card says. An ability with no cost on its action costs no mana: Street
 * Wraith cycles for 2 life, and the {3}{B}{B} on the card is for casting it.
 */
function playCost(kind: PlayKind, action: LegalAction, card: CardData | undefined): string[] {
  if (action.manaCost) return action.manaCost;
  return kind === LegalActionType.ACTIVATE_ABILITY ? [] : card?.manaCost ?? [];
}

export const NOT_ENOUGH_MANA = 'You may not have enough untapped mana for this yet.';

function cardsById(state: GetGameStateResponse): Map<number, CardData> {
  const zones = mapGameStateToZones(state);
  const all = [...zones.hand, ...zones.battlefield, ...zones.graveyard, ...zones.exile];
  return new Map(all.map((card) => [card.objectId, card]));
}

/** Two copies of a card in hand make the same play, so they share a button. */
function mergeCopies(options: PlayOption[], option: PlayOption): PlayOption[] {
  const same = options.find((existing) => existing.label === option.label
    && existing.kind === option.kind
    && existing.kind !== LegalActionType.ACTIVATE_ABILITY);
  if (same) {
    same.copies += 1;
    return options;
  }
  return [...options, option];
}

/** The plays the player can start, one button each, with the affordable ones first. */
export function playOptions(
  state: GetGameStateResponse,
  legalActions: readonly LegalAction[],
  playerId: string,
): PlayOption[] {
  const cards = cardsById(state);
  const me = state.players.find((player) => player.playerId === playerId);
  const isAffordable = makeAffordabilityCheck(me?.manaPool ?? EMPTY_POOL, legalActions, me?.lifeTotal);
  return legalActions
    .filter((action) => PLAY_KINDS.has(action.actionType) && action.objectId != null)
    .map((action) => {
      const kind = action.actionType as PlayKind;
      const card = cards.get(action.objectId!);
      const name = card?.name ?? `card ${action.objectId}`;
      const verb = VERBS[kind];
      const label = kind === LegalActionType.ACTIVATE_ABILITY && action.description
        ? `${verb} ${name}: ${abilityLabel(action.description)}`
        : `${verb} ${name}`;
      const cost = playCost(kind, action, card);
      const affordable = possibleCosts(cost, action.targetCosts).some(isAffordable);
      return { action, kind, card, label, affordable, copies: 1 };
    })
    .reduce<PlayOption[]>(mergeCopies, [])
    .sort((a, b) => Number(b.affordable) - Number(a.affordable));
}

export function optionCost(option: PlayOption): string[] {
  return playCost(option.kind, option.action, option.card);
}

/** CR 601.2f: the server's sentence about a cost that only some targets give. */
export function targetCostNote(option: PlayOption): string | undefined {
  return option.kind === LegalActionType.CAST_SPELL ? option.action.description : undefined;
}
