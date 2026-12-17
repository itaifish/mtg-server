import { LegalActionType } from '@/types/enums';
import type { CardInfo, GetGameStateResponse, PermanentInfo } from '@/types/api';
import type { LegalAction, ManaPoolInfo, ManaPoolSlotInfo } from '@/types/models';
import type { CardOracle } from './useCardOracle';
import type { PurposeOf } from '@/utils/affordability';
import { UNNAMED_PURPOSE } from '@/utils/manaPayment';
import type { SpendPurpose } from '@/utils/manaPayment';

const CREATURE_TYPE = 'Creature';
const LAND_TYPE = 'Land';
const ELDRAZI_SUBTYPE = 'Eldrazi';
/** CR 205.4a */
const LEGENDARY_SUPERTYPE = 'Legendary';
/**
 * CR 113.6b: an ability that names the zones it works in works there, so
 * this text of Grist, the Hunger Tide makes the card in hand a creature.
 */
const CREATURE_OFF_THE_BATTLEFIELD = /isn't on the battlefield, it's an? [^.\n]*\bcreature in addition to its other types/;
/** CR 702.114a: devoid makes a card colorless whatever its mana cost. */
const DEVOID = 'Devoid';
/** The dash between the types and the subtypes of a Scryfall type line. */
const SUBTYPE_SEPARATOR = '\u2014';
/** CR 105.2, 107.4a: a mana cost with one of these letters makes the card colored. */
const COLORED_LETTER = /[WUBRG]/;

export type PurposeCard = Pick<CardInfo, 'cardTypes'> & Partial<Pick<CardInfo, 'manaCost'>>;

function wordsOf(typeLinePart: string | undefined): string[] {
  return (typeLinePart ?? '').trim().split(/\s+/).filter(Boolean);
}

function subtypesOf(typeLine: string): string[] {
  return wordsOf(typeLine.split(SUBTYPE_SEPARATOR)[1]);
}

/** CR 205.3b, 205.4a: the supertypes and card types come before the dash. */
function typesOf(typeLine: string): string[] {
  return wordsOf(typeLine.split(SUBTYPE_SEPARATOR)[0]);
}

/** CR 202.2: a card with no colored mana symbol, and no devoid, is colorless. */
function isColorless(card: PurposeCard, oracle: CardOracle): boolean {
  if (oracle.oracleText.includes(DEVOID)) return true;
  return !COLORED_LETTER.test(card.manaCost?.join('') ?? oracle.manaCost ?? '');
}

/**
 * CR 106.6: what the mana that casts `card` is spent on. The game state
 * lists no supertypes, and no subtypes for cards in hand, so the legendary
 * and Eldrazi checks read the type line from `oracle`. Until it loads, the
 * spell counts as neither. CR 113.6b: the game state lists the printed card
 * types of a card in hand, so a card that its text makes a creature there
 * is a creature spell once `oracle` loads.
 */
export function spendPurposeFor(card: PurposeCard | undefined, oracle: CardOracle | null): SpendPurpose {
  if (!card) return UNNAMED_PURPOSE;
  const isColorlessEldrazi = oracle != null
    && subtypesOf(oracle.typeLine).includes(ELDRAZI_SUBTYPE)
    && isColorless(card, oracle);
  const isLegendarySpell = oracle != null && typesOf(oracle.typeLine).includes(LEGENDARY_SUPERTYPE);
  const isCreatureSpell = card.cardTypes.includes(CREATURE_TYPE)
    || (oracle != null && CREATURE_OFF_THE_BATTLEFIELD.test(oracle.oracleText));
  return { isCreatureSpell, isColorlessEldrazi, isLegendarySpell, isLandAbility: false };
}

/** CR 106.6 */
export function abilityPurposeFor(source: PurposeCard | undefined, oracle: CardOracle | null): SpendPurpose {
  return {
    ...UNNAMED_PURPOSE,
    isColorlessEldrazi: spendPurposeFor(source, oracle).isColorlessEldrazi,
    isLandAbility: source?.cardTypes.includes(LAND_TYPE) ?? false,
  };
}

/** Whether any slot of `pool` holds mana with a restriction. */
export function hasRestrictedMana(pool: ManaPoolInfo | undefined): boolean {
  if (!pool) return false;
  const slots: ManaPoolSlotInfo[] = Object.values(pool);
  return slots.some((slot) => (slot.restricted ?? []).some((entry) => entry.amount > 0));
}

export function costCardOf(
  state: GetGameStateResponse | null | undefined,
  objectId: number | undefined,
  isAbility: boolean,
): CardInfo | PermanentInfo | undefined {
  const isCostObject = (candidate: { objectId: number }) => candidate.objectId === objectId;
  return state?.hand?.find(isCostObject)
    ?? (isAbility ? state?.battlefield?.find(isCostObject) : undefined);
}

const PURPOSE_BY_PLAY: Partial<Record<LegalActionType, typeof spendPurposeFor>> = {
  [LegalActionType.CAST_SPELL]: spendPurposeFor,
  [LegalActionType.ACTIVATE_ABILITY]: abilityPurposeFor,
};

function playCardOf(state: GetGameStateResponse | null | undefined, play: LegalAction) {
  return costCardOf(state, play.objectId, play.actionType === LegalActionType.ACTIVATE_ABILITY);
}

export function purposeCardNames(
  state: GetGameStateResponse | null | undefined,
  legalActions: readonly LegalAction[],
  playerId: string | null | undefined,
): string[] {
  const pool = state?.players.find((player) => player.playerId === playerId)?.manaPool;
  const restrictedManaInPlay = hasRestrictedMana(pool)
    || legalActions.some((action) => hasRestrictedMana(action.manaProduced));
  if (!restrictedManaInPlay) return [];
  const names = legalActions
    .filter((action) => PURPOSE_BY_PLAY[action.actionType] !== undefined)
    .map((action) => playCardOf(state, action)?.name)
    .filter((name): name is string => name !== undefined);
  return [...new Set(names)].sort();
}

/** CR 106.6: what the mana that pays for each spell or ability in the legal actions is spent on. */
export function playPurposeOf(
  state: GetGameStateResponse | null | undefined,
  oracles: ReadonlyMap<string, CardOracle | null>,
): PurposeOf {
  return (play) => {
    const purposeFor = PURPOSE_BY_PLAY[play.actionType];
    const card = playCardOf(state, play);
    if (!purposeFor || !card) return UNNAMED_PURPOSE;
    return purposeFor(card, oracles.get(card.name) ?? null);
  };
}
