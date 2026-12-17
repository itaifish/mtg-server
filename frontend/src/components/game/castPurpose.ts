import type { CardInfo } from '@/types/api';
import type { ManaPoolInfo, ManaPoolSlotInfo } from '@/types/models';
import type { CardOracle } from './useCardOracle';
import { UNNAMED_PURPOSE } from '@/utils/manaPayment';
import type { SpendPurpose } from '@/utils/manaPayment';

const CREATURE_TYPE = 'Creature';
const ELDRAZI_SUBTYPE = 'Eldrazi';
/** CR 702.114a: devoid makes a card colorless whatever its mana cost. */
const DEVOID = 'Devoid';
/** The dash between the types and the subtypes of a Scryfall type line. */
const SUBTYPE_SEPARATOR = '\u2014';
/** CR 105.2, 107.4a: a mana cost with one of these letters makes the card colored. */
const COLORED_LETTER = /[WUBRG]/;

export type PurposeCard = Pick<CardInfo, 'cardTypes'> & Partial<Pick<CardInfo, 'manaCost'>>;

function subtypesOf(typeLine: string): string[] {
  const subtypes = typeLine.split(SUBTYPE_SEPARATOR)[1] ?? '';
  return subtypes.trim().split(/\s+/).filter(Boolean);
}

/** CR 202.2: a card with no colored mana symbol, and no devoid, is colorless. */
function isColorless(card: PurposeCard, oracle: CardOracle): boolean {
  if (oracle.oracleText.includes(DEVOID)) return true;
  return !COLORED_LETTER.test(card.manaCost?.join('') ?? oracle.manaCost ?? '');
}

/**
 * CR 106.6: what the mana that casts `card` is spent on. The game state
 * lists no subtypes for cards in hand, so the Eldrazi check reads the type
 * line from `oracle`. Until it loads, the spell counts as not Eldrazi.
 */
export function spendPurposeFor(card: PurposeCard | undefined, oracle: CardOracle | null): SpendPurpose {
  if (!card) return UNNAMED_PURPOSE;
  const isColorlessEldrazi = oracle != null
    && subtypesOf(oracle.typeLine).includes(ELDRAZI_SUBTYPE)
    && isColorless(card, oracle);
  return { isCreatureSpell: card.cardTypes.includes(CREATURE_TYPE), isColorlessEldrazi };
}

/** CR 106.6 */
export function abilityPurposeFor(source: PurposeCard | undefined, oracle: CardOracle | null): SpendPurpose {
  return { isCreatureSpell: false, isColorlessEldrazi: spendPurposeFor(source, oracle).isColorlessEldrazi };
}

/** Whether any slot of `pool` holds mana with a restriction. */
export function hasRestrictedMana(pool: ManaPoolInfo | undefined): boolean {
  if (!pool) return false;
  const slots: ManaPoolSlotInfo[] = Object.values(pool);
  return slots.some((slot) => (slot.restricted ?? []).some((entry) => entry.amount > 0));
}
