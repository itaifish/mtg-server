import { expect, type Page } from '@playwright/test';

const OPENING_HAND_SIZE = 7;
const OPENING_HAND_TIMEOUT_MS = 60_000;
/** Set by MulliganHand on each card button, with the card's name as the value. */
const HAND_CARD_ATTRIBUTE = 'data-hand-card';

/**
 * The cards a spec's steps need in each opening hand of its seed. A player
 * with no list is not checked.
 */
export interface OpeningHands {
  seed: number;
  alice?: readonly string[];
  bob?: readonly string[];
}

/** The cards of `expected` that `dealt` does not hold, counting copies. */
export function missingCards(expected: readonly string[], dealt: readonly string[]): string[] {
  const left = [...dealt];
  return expected.filter((card) => {
    const index = left.indexOf(card);
    if (index === -1) return true;
    left.splice(index, 1);
    return false;
  });
}

/**
 * Fails with the seed, the missing cards and the dealt hand when the opening
 * hand on `page` lacks one of `cards`. A change to the server's use of the
 * random number generator or to a preset deals other cards from the same
 * seed, and the later steps would then fail as click timeouts.
 */
export async function expectOpeningHand(
  page: Page,
  player: string,
  seed: number,
  cards: readonly string[],
): Promise<void> {
  const hand = page.getByRole('region', { name: 'Mulligan decision' }).locator(`button[${HAND_CARD_ATTRIBUTE}]`);
  await expect(hand, `${player}'s opening hand of ${OPENING_HAND_SIZE} cards did not show`)
    .toHaveCount(OPENING_HAND_SIZE, { timeout: OPENING_HAND_TIMEOUT_MS });
  const dealt = await hand.evaluateAll(
    (buttons, attribute) => buttons.map((button) => button.getAttribute(attribute) ?? ''),
    HAND_CARD_ATTRIBUTE,
  );
  const missing = missingCards(cards, dealt);
  expect(
    missing,
    `Game seed ${seed} no longer deals ${missing.join(', ')} to ${player} (dealt: ${dealt.join(', ')}). `
      + 'The steps of this spec follow the hand its doc comment names: find a seed that deals it, or change the steps.',
  ).toEqual([]);
}
