import { expect, test } from '@playwright/test';
import {
  ALICE,
  BOB,
  PRESETS,
  castingFrame,
  chooseOne,
  clickUntil,
  concede,
  exile,
  gameLog,
  graveyard,
  lifeTotal,
  passButton,
  pay,
  playLand,
  requireGameSeed,
  startCast,
  startSeededGame,
  type OpeningHands,
} from './support/game';

/** Alice (Izzet Prowess) holds a Mountain and Lava Dart on her first turn. */
const GAME_SEED = 1;
const GAME_NAME_PREFIX = 'Flashback e2e';
const LAVA_DART = 'Lava Dart';
const STARTING_LIFE = 20;
const DART_DAMAGE = 1;
const FROM_GRAVEYARD = `Cast ${LAVA_DART} from your graveyard`;
/** Lava Dart's flashback cost is "Sacrifice a Mountain". */
const SACRIFICE_PROMPT = 'Choose the permanents to sacrifice for the cost';

const OPENING_HANDS: OpeningHands = {
  seed: GAME_SEED,
  alice: ['Mountain', LAVA_DART],
};

requireGameSeed(GAME_SEED);

test('a flashback card is cast from the graveyard view, then shows in exile', async ({ browser }) => {
  const { alice, bob, players, close } = await startSeededGame(
    browser,
    `${GAME_NAME_PREFIX} ${Date.now()}`,
    PRESETS.izzetProwess,
    PRESETS.dimirControl,
    OPENING_HANDS,
  );

  await playLand(alice, 'Mountain');
  await startCast(alice, LAVA_DART);
  await pay(alice, LAVA_DART);
  const fromHand = castingFrame(alice, LAVA_DART);
  await fromHand.getByRole('button', { name: `Target ${BOB} (opponent)`, exact: true }).click();
  await fromHand.getByRole('button', { name: 'Cast', exact: true }).click();
  await clickUntil(graveyard(alice, ALICE, 1), [passButton(bob)]);
  await expect(lifeTotal(alice, STARTING_LIFE - DART_DAMAGE)).toBeVisible();

  await graveyard(alice, ALICE, 1).click();
  const yard = alice.getByRole('dialog', { name: 'Your Graveyard' });
  await expect(yard.getByRole('button', { name: FROM_GRAVEYARD })).toBeVisible();
  await alice.screenshot({ path: 'e2e/test-results/flashback-graveyard.png' });
  await yard.getByRole('button', { name: FROM_GRAVEYARD }).click();
  await expect(yard).toBeHidden();

  await pay(alice, LAVA_DART);
  const flashback = castingFrame(alice, LAVA_DART);
  await alice.screenshot({ path: 'e2e/test-results/flashback-casting.png' });
  await flashback.getByRole('button', { name: `Target ${BOB} (opponent)`, exact: true }).click();
  await flashback.getByRole('button', { name: 'Cast', exact: true }).click();
  await chooseOne(alice, SACRIFICE_PROMPT, 'Mountain');
  await expect(gameLog(alice)).toContainText(`${ALICE} cast ${LAVA_DART}`);
  await clickUntil(exile(alice, 1), [passButton(bob)]);
  for (const page of players) {
    await expect(lifeTotal(page, STARTING_LIFE - 2 * DART_DAMAGE)).toBeVisible();
  }

  // CR 702.34a: a spell cast with flashback is exiled as it leaves the stack.
  await exile(alice, 1).click();
  const exiled = alice.getByRole('dialog', { name: 'Exile' });
  await expect(exiled.getByRole('button', { name: `Show ${LAVA_DART}`, exact: true })).toBeVisible();
  await alice.screenshot({ path: 'e2e/test-results/exile-zone.png' });
  await exiled.getByRole('button', { name: 'Close', exact: true }).click();
  await expect(graveyard(alice, ALICE, 1)).toBeVisible();

  await concede(alice, players, BOB);
  await close();
});
