import { expect, test } from '@playwright/test';
import {
  ALICE,
  BOB,
  PRESETS,
  answerYesNo,
  concede,
  gameLog,
  graveyard,
  passButton,
  passToMainPhase,
  pay,
  playLand,
  requireGameSeed,
  stack,
  startCast,
  startSeededGame,
  type OpeningHands,
} from './support/game';

/**
 * Alice (Ruby Storm) holds Desperate Ritual and Wish, and has three untapped
 * lands on turn 5. After Desperate Ritual she cannot pay for another spell.
 */
const GAME_SEED = 356;
const GAME_NAME_PREFIX = 'Hold priority e2e';
const RITUAL = 'Desperate Ritual';
const HOLD_ON_LABEL = 'Holding Priority';

const OPENING_HANDS: OpeningHands = {
  seed: GAME_SEED,
  alice: ['Mountain', 'Desperate Ritual', 'Wish'],
};

requireGameSeed(GAME_SEED);

test('hold priority keeps a spell on the stack with "Skip idle steps" on', async ({ browser }) => {
  const { alice, bob, players, close } = await startSeededGame(
    browser,
    `${GAME_NAME_PREFIX} ${Date.now()}`,
    PRESETS.rubyStorm,
    PRESETS.dimirControl,
    OPENING_HANDS,
  );

  await playLand(alice, 'Mountain');
  await passToMainPhase(players, bob, 2);
  await playLand(bob, 'Swamp');
  await passToMainPhase(players, alice, 3);
  await playLand(alice, 'Mountain');
  await passToMainPhase(players, bob, 4);
  await playLand(bob, 'Island');
  await passToMainPhase(players, alice, 5);
  await playLand(alice, 'Blood Crypt');
  await answerYesNo(alice, 'Pay 2 life?', true);

  const skip = alice.getByRole('button', { name: 'Skip idle steps', exact: true });
  await expect(skip).toHaveAttribute('aria-pressed', 'true');
  await alice.getByRole('button', { name: 'Hold Priority', exact: true }).click();
  const holding = alice.getByRole('button', { name: HOLD_ON_LABEL, exact: true });
  await expect(holding).toHaveAttribute('aria-pressed', 'true');
  await alice.screenshot({ path: 'e2e/test-results/hold-priority-on.png' });

  await startCast(alice, RITUAL);
  await pay(alice, RITUAL);
  await expect(gameLog(alice)).toContainText(`${ALICE} cast ${RITUAL}`);
  await expect(stack(alice)).toContainText(RITUAL);
  await expect(passButton(alice)).toBeVisible();
  // The idle-step pass would have acted within a poll interval or two.
  await alice.waitForTimeout(3_000);
  await expect(stack(alice)).toContainText(RITUAL);
  await expect(passButton(alice)).toBeVisible();
  await alice.screenshot({ path: 'e2e/test-results/hold-priority-stack.png' });

  await passButton(alice).click();
  await passButton(bob).click();
  await expect(graveyard(alice, ALICE, 1)).toBeVisible();

  await concede(alice, players, BOB);
  await close();
});
