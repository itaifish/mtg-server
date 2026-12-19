import { expect, test } from '@playwright/test';
import {
  PRESETS,
  mainPhaseHint,
  requireGameSeed,
  startSeededGame,
  type OpeningHands,
} from './support/game';

/** Alice opens with Leyline of the Guildpact in Domain Zoo. */
const GAME_SEED = 4;
const GAME_NAME_PREFIX = 'Opening hand e2e';
const LEYLINE = 'Leyline of the Guildpact';
const BEGIN_WITH_LEYLINE = 'Begin the game with Leyline of the Guildpact on the battlefield';

const OPENING_HANDS: OpeningHands = {
  seed: GAME_SEED,
  alice: [LEYLINE],
};

requireGameSeed(GAME_SEED);

test('the opening-hand action begins the game with Leyline of the Guildpact', async ({ browser }) => {
  const { alice, close } = await startSeededGame(
    browser,
    `${GAME_NAME_PREFIX} ${Date.now()}`,
    PRESETS.domainZoo,
    PRESETS.azoriusControl,
    OPENING_HANDS,
    { stopAt: 'openingHandActions' },
  );

  const begin = alice.getByRole('button', { name: BEGIN_WITH_LEYLINE });
  await expect(begin).toBeVisible();
  await begin.click();

  await expect(mainPhaseHint(alice)).toBeVisible();
  await expect(alice.getByRole('region', { name: 'Opening hand' })).toBeHidden();
  await close();
});
