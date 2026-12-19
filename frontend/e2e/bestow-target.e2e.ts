import { expect, test, type Page } from '@playwright/test';
import {
  ALICE,
  BOB,
  PRESETS,
  actions,
  answerYesNo,
  castingFrame,
  clickUntil,
  concede,
  decision,
  gameLog,
  graveyard,
  holdPriority,
  stopSkippingIdleSteps,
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
 * Alice (Rakdos Delirium) opens with two Blood Crypts, Nethergoyf and two
 * Street Wraiths, and the first cycle draws Detective's Phoenix. Bob (Izzet
 * Prowess) opens with Mountain and Monastery Swiftspear.
 */
const GAME_SEED = 138;
const GAME_NAME_PREFIX = 'Bestow e2e';
const PHOENIX = "Detective's Phoenix";
const ALICE_CREATURE = 'Nethergoyf';
const BOB_CREATURE = 'Monastery Swiftspear';
const CYCLER = 'Street Wraith';
const CYCLED = 2;
const WAY_PROMPT = 'Choose how to cast the spell';
const EVIDENCE_PROMPT = 'Choose the cards to exile for the cost';
const ENCHANTED_ATTACKER = `${ALICE_CREATURE} 2/3`;

const OPENING_HANDS: OpeningHands = {
  seed: GAME_SEED,
  alice: ['Blood Crypt', 'Blood Crypt', 'Nethergoyf', 'Street Wraith', 'Street Wraith'],
  bob: ['Mountain', 'Monastery Swiftspear'],
};

requireGameSeed(GAME_SEED);

/** Cycles Street Wraith, which costs 2 life and no mana, and waits for it to reach the graveyard. */
async function cycle(alice: Page, inGraveyard: number): Promise<void> {
  await actions(alice).getByRole('button', { name: new RegExp(`^Cycle ${CYCLER}`) }).first().click();
  await castingFrame(alice, CYCLER).getByRole('button', { name: 'Activate', exact: true }).click();
  await expect(graveyard(alice, ALICE, inGraveyard)).toBeVisible();
}

test("Detective's Phoenix is bestowed onto the creature the caster picks", async ({ browser }) => {
  const { alice, bob, players, close } = await startSeededGame(
    browser,
    `${GAME_NAME_PREFIX} ${Date.now()}`,
    PRESETS.rakdosDelirium,
    PRESETS.izzetProwess,
    OPENING_HANDS,
  );

  await playLand(alice, 'Blood Crypt');
  await answerYesNo(alice, 'Pay 2 life?', true);
  await startCast(alice, ALICE_CREATURE);
  await pay(alice, ALICE_CREATURE);
  await expect(gameLog(alice)).toContainText(`Alice cast ${ALICE_CREATURE}`);
  for (let cycled = 1; cycled <= CYCLED; cycled += 1) {
    await cycle(alice, cycled);
  }
  await expect(gameLog(alice).getByText(`Alice discarded ${CYCLER}`, { exact: true })).toHaveCount(CYCLED);

  await passToMainPhase(players, bob, 2);
  await playLand(bob, 'Mountain');
  await startCast(bob, BOB_CREATURE);
  await pay(bob, BOB_CREATURE);
  await expect(gameLog(bob)).toContainText(`Bob cast ${BOB_CREATURE}`);

  // The second Blood Crypt comes in tapped. The first one pays for the bestow.
  await passToMainPhase(players, alice, 3);
  await playLand(alice, 'Blood Crypt');
  await answerYesNo(alice, 'Pay 2 life?', false);
  await stopSkippingIdleSteps(alice);
  await holdPriority(alice);
  await startCast(alice, PHOENIX);
  const frame = castingFrame(alice, PHOENIX);
  await frame.getByRole('button', { name: 'Bestow onto a creature', exact: true }).click();
  await alice.getByRole('region', { name: 'Mana abilities' }).getByRole('button', { name: /^Blood Crypt \{R\}/ }).click();
  await expect(frame).not.toContainText('No mana');
  await frame.getByRole('button', { name: 'Choose Targets', exact: true }).click();

  const targets = frame.getByRole('group', { name: 'Legal targets' });
  await expect(targets.getByRole('button')).toHaveText([`${ALICE_CREATURE} (yours)`, `${BOB_CREATURE} (Bob's)`]);
  await targets.getByRole('button', { name: `Target ${ALICE_CREATURE} (yours)`, exact: true }).click();
  await frame.getByRole('button', { name: 'Cast', exact: true }).click();

  // The overlay sends the bestow way with the cast, so the next question is the evidence.
  const choice = decision(alice);
  await expect(choice).toContainText(EVIDENCE_PROMPT);
  await expect(choice).not.toContainText(WAY_PROMPT);
  const wraiths = choice.getByRole('button', { name: new RegExp(`^${CYCLER} `) });
  await expect(wraiths).toHaveCount(CYCLED);
  for (let picked = 0; picked < CYCLED; picked += 1) {
    await wraiths.nth(picked).click();
  }
  await choice.getByRole('button', { name: `Confirm (${CYCLED})`, exact: true }).click();
  await expect(choice).toBeHidden();

  for (const page of players) {
    await expect(gameLog(page)).toContainText(`Alice cast ${PHOENIX} for its bestow cost targeting ${ALICE_CREATURE}`);
    await expect(stack(page)).toContainText(`Targets: ${ALICE_CREATURE}`);
  }
  for (const page of players) {
    await expect(gameLog(page).getByText(`${CYCLER} was exiled from Alice's graveyard (x${CYCLED})`)).toBeVisible();
    await expect(graveyard(page, ALICE, 0)).toBeVisible();
  }

  // Once the Aura resolves, Nethergoyf is 0/1 with an empty graveyard, and
  // the Aura gives it +2/+2. The Aura is no creature, so it cannot attack.
  const attackers = alice.getByRole('region', { name: 'Declare attackers' });
  await clickUntil(attackers, [passButton(alice), passButton(bob)]);
  await expect(stack(alice)).toBeHidden();
  await expect(attackers.getByRole('button', { name: ENCHANTED_ATTACKER, exact: true })).toBeVisible();
  await expect(attackers.getByRole('button', { name: new RegExp(`^${PHOENIX}`) })).toHaveCount(0);

  await concede(alice, players, BOB);
  await close();
});
