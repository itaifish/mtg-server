import { expect, test, type Locator, type Page } from '@playwright/test';
import {
  ALICE,
  BOB,
  PRESETS,
  answerYesNo,
  castingFrame,
  chooseOne,
  clickUntil,
  concede,
  gameLog,
  graveyard,
  lifeTotal,
  passButton,
  passPriorityUntil,
  passToMainPhase,
  pay,
  playLand,
  requireGameSeed,
  stack,
  startCast,
  startSeededGame,
  stopSkippingIdleSteps,
  type OpeningHands,
} from './support/game';

/**
 * Alice (Ruby Storm) holds Desperate Ritual and Wish, draws Pyretic Ritual
 * and Manamorphose, and has three untapped lands on turn 5.
 */
const GAME_SEED = 356;
const GAME_NAME_PREFIX = 'Storm pass until e2e';
const STACK_IS_EMPTY = 'Stack is empty';
const PASSING_STATUS = 'Passing until the stack is empty';
const STORM_CARD = 'Grapeshot';
/** Manamorphose adds two mana, and the server asks for each color in turn. */
const MANA_COLOR_PROMPTS = [
  'Choose the color of the first of two mana to add',
  'Choose the color of the second of two mana to add',
] as const;
const WISH_PROMPT = 'Choose a card from outside the game to play this turn';
const COPY_TARGET_PROMPT = 'Choose the target of the copy';
const STARTING_LIFE = 20;
const SHOCK_LAND_LIFE_COST = 2;
/** The spells cast before Grapeshot: two rituals, Manamorphose and Wish. */
const SPELLS_BEFORE_STORM = ['Desperate Ritual', 'Pyretic Ritual', 'Manamorphose', 'Wish'] as const;
const STORM_COPIES = SPELLS_BEFORE_STORM.length;
const GRAPESHOT_HITS = STORM_COPIES + 1;

const OPENING_HANDS: OpeningHands = {
  seed: GAME_SEED,
  alice: ['Mountain', 'Desperate Ritual', 'Wish'],
};

requireGameSeed(GAME_SEED);

/** Casts a spell with no targets from the Actions list and pays for it. */
async function cast(page: Page, card: string): Promise<void> {
  await startCast(page, card);
  await pay(page, card);
  await expect(gameLog(page)).toContainText(`Alice cast ${card}`);
}

/**
 * Bob passes whenever he gets priority, until `done` shows. Bob holds Orcish
 * Bowmasters and the mana for it, so "Skip idle steps" does not pass for him
 * while a spell is on the stack.
 */
async function bobPassesUntil(bob: Page, done: Locator): Promise<void> {
  await clickUntil(done, [passButton(bob)]);
}

test('one "Pass Until" per player resolves Grapeshot and its four copies', async ({ browser }) => {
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

  const [desperate, pyretic, manamorphose, wish] = SPELLS_BEFORE_STORM;
  await cast(alice, desperate);
  await bobPassesUntil(bob, graveyard(alice, ALICE, 1));
  await cast(alice, pyretic);
  await bobPassesUntil(bob, graveyard(alice, ALICE, 2));
  await cast(alice, manamorphose);
  await bobPassesUntil(bob, alice.getByText(MANA_COLOR_PROMPTS[0]));
  for (const prompt of MANA_COLOR_PROMPTS) {
    await chooseOne(alice, prompt, 'Red');
  }
  await expect(graveyard(alice, ALICE, 3)).toBeVisible();
  await cast(alice, wish);
  await bobPassesUntil(bob, alice.getByText(WISH_PROMPT));
  await chooseOne(alice, WISH_PROMPT, STORM_CARD);
  await expect(graveyard(alice, ALICE, SPELLS_BEFORE_STORM.length)).toBeVisible();

  // Alice can pay for nothing after Grapeshot, so "Skip idle steps" would pass
  // for her. With it off, she passes with the control like a player who could respond.
  await stopSkippingIdleSteps(alice);
  await startCast(alice, STORM_CARD);
  await pay(alice, STORM_CARD);
  const frame = castingFrame(alice, STORM_CARD);
  await frame.getByRole('button', { name: `Target ${BOB} (opponent)`, exact: true }).click();
  await frame.getByRole('button', { name: 'Cast', exact: true }).click();
  for (const page of players) {
    await expect(gameLog(page)).toContainText(`Alice cast ${STORM_CARD} targeting ${BOB}`);
    await expect(stack(page)).toContainText('Storm: copy this spell for each spell cast before it this turn.');
  }

  await bobPassesUntil(bob, alice.getByText(COPY_TARGET_PROMPT));
  for (let copy = 0; copy < STORM_COPIES; copy += 1) {
    await chooseOne(alice, COPY_TARGET_PROMPT, `${BOB} (opponent)`);
  }
  for (const page of players) {
    const entries = stack(page).locator('[data-stack-entry]');
    await expect(entries).toHaveCount(GRAPESHOT_HITS);
    await expect(entries.filter({ hasText: `Targets: ${BOB}` })).toHaveCount(GRAPESHOT_HITS);
  }

  await passPriorityUntil(alice, STACK_IS_EMPTY);
  await expect(alice.getByRole('status').filter({ hasText: PASSING_STATUS })).toBeVisible();
  await bob.getByRole('button', { name: 'Pass Until…', exact: true }).click();
  await bob.screenshot({ path: 'e2e/test-results/pass-until-menu.png' });
  await bob.getByRole('group', { name: 'Pass priority until' }).getByRole('button', { name: STACK_IS_EMPTY, exact: true }).click();

  const bobLife = STARTING_LIFE - GRAPESHOT_HITS;
  for (const page of players) {
    await expect(lifeTotal(page, bobLife)).toBeVisible();
    await expect(lifeTotal(page, STARTING_LIFE - SHOCK_LAND_LIFE_COST)).toBeVisible();
    await expect(gameLog(page).getByText(`${STORM_CARD} dealt 1 damage to ${BOB}`, { exact: true })).toHaveCount(GRAPESHOT_HITS);
    await expect(stack(page)).toBeHidden();
  }
  await expect(passButton(alice)).toBeVisible();
  await expect(alice.getByRole('status').filter({ hasText: PASSING_STATUS })).toBeHidden();

  await concede(alice, players, BOB);
  await close();
});
