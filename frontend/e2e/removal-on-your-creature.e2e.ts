import { expect, test } from '@playwright/test';
import {
  BOB,
  PRESETS,
  answerYesNo,
  castingFrame,
  concede,
  decision,
  gameLog,
  holdPriority,
  stopSkippingIdleSteps,
  passToMainPhase,
  passUntil,
  pay,
  playLand,
  requireGameSeed,
  stack,
  startCast,
  startSeededGame,
  type OpeningHands,
} from './support/game';

/** Alice opens with Plains and Guide of Souls, and draws a red land for Galvanic Discharge on turn 3. */
const GAME_SEED = 33;
const GAME_NAME_PREFIX = 'Removal target e2e';
const CREATURE = 'Guide of Souls';
const REMOVAL = 'Galvanic Discharge';
const ENERGY_PAID = 3;

const OPENING_HANDS: OpeningHands = {
  seed: GAME_SEED,
  alice: ['Plains', 'Guide of Souls'],
};

requireGameSeed(GAME_SEED);

test('Galvanic Discharge offers only your creature when the opponent has none', async ({ browser }) => {
  const { alice, bob, players, close } = await startSeededGame(
    browser,
    `${GAME_NAME_PREFIX} ${Date.now()}`,
    PRESETS.borosEnergy,
    PRESETS.azoriusControl,
    OPENING_HANDS,
  );

  await playLand(alice, 'Plains');
  await startCast(alice, CREATURE);
  await pay(alice, CREATURE);
  await expect(gameLog(alice)).toContainText(`Alice cast ${CREATURE}`);

  // Bob plays a land so that the cleanup step asks for no discard. He never sacrifices it.
  await passToMainPhase(players, bob, 2);
  await playLand(bob, 'Arid Mesa');
  await expect(gameLog(bob)).toContainText('Bob played Arid Mesa');

  await passToMainPhase(players, alice, 3);
  await playLand(alice, 'Sacred Foundry');
  await answerYesNo(alice, 'Pay 2 life?', true);
  await stopSkippingIdleSteps(alice);
  await holdPriority(alice);
  await startCast(alice, REMOVAL);
  await pay(alice, REMOVAL);
  const frame = castingFrame(alice, REMOVAL);
  const targets = frame.getByRole('group', { name: 'Legal targets' });
  await expect(targets.getByRole('button')).toHaveCount(1);
  await targets.getByRole('button', { name: `Target ${CREATURE}` }).click();
  await frame.getByRole('button', { name: 'Cast', exact: true }).click();
  await expect(stack(bob)).toContainText(`Targets: ${CREATURE}`);
  await passUntil(decision(alice), alice, bob);
  const energy = decision(alice);
  await expect(energy).toContainText('Choose how much energy to pay');
  for (let paid = 0; paid < ENERGY_PAID; paid += 1) {
    await energy.getByRole('button', { name: 'Increase', exact: true }).click();
  }
  await energy.getByRole('button', { name: `Confirm (${ENERGY_PAID})` }).click();
  for (const page of players) {
    await expect(gameLog(page)).toContainText(`Alice cast ${REMOVAL} targeting ${CREATURE}`);
    await expect(gameLog(page)).toContainText(`${REMOVAL} dealt ${ENERGY_PAID} damage to ${CREATURE}`);
    await expect(gameLog(page)).toContainText(`${CREATURE} died`);
    await expect(stack(page)).toBeHidden();
  }

  await concede(alice, players, BOB);
  await close();
});
