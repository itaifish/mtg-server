import { expect, test } from '@playwright/test';
import {
  ALICE,
  BOB,
  PRESETS,
  castingFrame,
  clickUntil,
  concede,
  gameLog,
  graveyard,
  hasPriority,
  lifeTotal,
  passButton,
  passToMainPhase,
  pay,
  playLand,
  requireGameSeed,
  stack,
  stopSkippingIdleSteps,
  startCast,
  startSeededGame,
  type OpeningHands,
} from './support/game';

/**
 * Alice (Esper Blink) draws Phelia for turn 3 and keeps Ephemerate. Bob
 * (Boros Energy) opens with Mountain and Lightning Bolt.
 */
const GAME_SEED = 2684;
const GAME_NAME_PREFIX = 'Blink e2e';
const CREATURE = 'Phelia, Exuberant Shepherd';
const REMOVAL = 'Lightning Bolt';
const FLICKER = 'Ephemerate';
const STARTING_LIFE = 20;
const BOLT_IN_GRAVEYARD = 1;
const STACK_WITH_BOLT_ONLY = /^Stack \(1\)/;

const OPENING_HANDS: OpeningHands = {
  seed: GAME_SEED,
  alice: ['Plains', 'Ephemerate'],
  bob: ['Mountain', 'Lightning Bolt'],
};

requireGameSeed(GAME_SEED);

test('Ephemerate flickers a creature in response to Lightning Bolt', async ({ browser }) => {
  const { alice, bob, players, close } = await startSeededGame(
    browser,
    `${GAME_NAME_PREFIX} ${Date.now()}`,
    PRESETS.esperBlink,
    PRESETS.borosEnergy,
    OPENING_HANDS,
  );

  await playLand(alice, 'Plains');
  await passToMainPhase(players, bob, 2);
  await playLand(bob, 'Mountain');

  await passToMainPhase(players, alice, 3);
  await playLand(alice, 'Swamp');
  await startCast(alice, CREATURE);
  await pay(alice, CREATURE);
  await expect(gameLog(alice)).toContainText(`Alice cast ${CREATURE}`);

  // Bob plays a land so that the cleanup step asks for no discard. He never sacrifices it.
  await passToMainPhase(players, bob, 4);
  await playLand(bob, 'Arid Mesa');

  await passToMainPhase(players, alice, 5);
  // Bob gets priority in Alice's main phase only with "Skip idle steps" off.
  await stopSkippingIdleSteps(bob);
  await passButton(alice).click();

  // A play made on a state the page has not refreshed past yet is refused and
  // dropped, so Bob waits until his page shows that he has priority.
  await expect(hasPriority(bob)).toBeVisible();
  await startCast(bob, REMOVAL);
  await pay(bob, REMOVAL);
  const bolt = castingFrame(bob, REMOVAL);
  await bolt.getByRole('group', { name: 'Legal targets' }).getByRole('button', { name: `Target ${CREATURE}` }).click();
  await bolt.getByRole('button', { name: 'Cast', exact: true }).click();
  await expect(stack(alice)).toContainText(`Targets: ${CREATURE}`);

  await startCast(alice, FLICKER);
  await pay(alice, FLICKER);
  const flicker = castingFrame(alice, FLICKER);
  const flickerTargets = flicker.getByRole('group', { name: 'Legal targets' });
  await expect(flickerTargets.getByRole('button')).toHaveCount(1);
  await flickerTargets.getByRole('button', { name: `Target ${CREATURE}` }).click();
  await flicker.getByRole('button', { name: 'Cast', exact: true }).click();

  for (const page of players) {
    const entries = stack(page).locator('[data-stack-entry]');
    await expect(entries).toHaveCount(2);
    await expect(entries.first()).toContainText(FLICKER);
    await expect(entries.last()).toContainText(REMOVAL);
  }

  // Ephemerate resolves first. Alice cannot pay for anything else, so the game
  // gives priority back to Bob with Lightning Bolt alone on the stack.
  await clickUntil(stack(bob).getByRole('button', { name: STACK_WITH_BOLT_ONLY }), [passButton(bob)]);
  for (const page of players) {
    await expect(gameLog(page)).toContainText(`Alice cast ${FLICKER} targeting ${CREATURE}`);
    await expect(gameLog(page)).toContainText(`${CREATURE} was exiled`);
    await expect(stack(page).locator('[data-stack-entry]')).toHaveText([new RegExp(REMOVAL)]);
  }

  // CR 400.7, 608.2b: the creature came back as a new object, so Lightning
  // Bolt has no legal target and does nothing.
  await clickUntil(graveyard(bob, BOB, BOLT_IN_GRAVEYARD), [passButton(bob)]);
  for (const page of players) {
    await expect(stack(page)).toBeHidden();
    await expect(gameLog(page)).not.toContainText(`${REMOVAL} dealt`);
    // Rebound exiles Ephemerate, so Alice's graveyard stays empty without Phelia in it.
    await expect(graveyard(page, ALICE, 0)).toBeVisible();
    await expect(lifeTotal(page, STARTING_LIFE)).toHaveCount(players.length);
  }

  await concede(bob, players, ALICE);
  await close();
});
