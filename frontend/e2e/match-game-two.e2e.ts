import { expect, test, type Locator, type Page } from '@playwright/test';
import { expectOpeningHands, requireGameSeed, type OpeningHands } from './support/game';

/** The seed the CI job runs the server with. Alice opens game 1 with Sacred Foundry. */
const GAME_SEED = 4;
const GAME_NAME_PREFIX = 'Match e2e';
const ALICE = 'Alice';
const BOB = 'Bob';
const BOROS_PRESET = 'Preset: Boros Energy (caquaa)';
const TRON_PRESET = 'Preset: Eldrazi Tron (Jumba)';
const MAIN_PHASE_HINT = /^Your turn: main phase\./;
const PREGAME_TIMEOUT_MS = 60_000;
const MATCH_TIMEOUT_MS = 120_000;
const POLL_INTERVALS_MS = [250, 500, 1_000];
const CLICK_TIMEOUT_MS = 2_000;

const GAME_ONE_HANDS: OpeningHands = { seed: GAME_SEED, alice: ['Sacred Foundry'] };

requireGameSeed(GAME_SEED);

function gameLog(page: Page): Locator {
  return page.getByRole('log', { name: 'Game events' });
}

function matchScore(page: Page, score: string): Locator {
  return page.getByRole('status', { name: 'Match score' }).getByText(score);
}

async function isShown(locator: Locator): Promise<boolean> {
  return locator.isVisible().catch(() => false);
}

/** Presses the first button that is on screen, and repeats until `done` shows. */
async function clickUntil(done: Locator, buttons: Locator[], timeout: number): Promise<void> {
  await expect
    .poll(
      async () => {
        if (await isShown(done)) return true;
        for (const button of buttons) {
          if (await isShown(button)) {
            await button.click({ timeout: CLICK_TIMEOUT_MS }).catch(() => undefined);
            break;
          }
        }
        return false;
      },
      { timeout, intervals: POLL_INTERVALS_MS },
    )
    .toBe(true);
}

async function chooseDeck(scope: Page | Locator, preset: string): Promise<void> {
  await scope.getByLabel('Deck', { exact: true }).selectOption({ label: preset });
  await expect(scope.getByText(/cards, \d+ in the sideboard/)).toBeVisible();
}

async function reachMainPhase(alice: Page, bob: Page, hands: OpeningHands): Promise<void> {
  const players = [alice, bob];
  const openingHand = alice.getByRole('heading', { name: 'Opening Hand' });
  await clickUntil(
    openingHand,
    [
      alice.getByRole('button', { name: 'I go first', exact: true }),
      bob.getByRole('button', { name: `${ALICE} goes first`, exact: true }),
    ],
    PREGAME_TIMEOUT_MS,
  );
  await expectOpeningHands(alice, bob, hands);
  await clickUntil(
    alice.locator('.turn-guide').getByText(MAIN_PHASE_HINT),
    players.map((page) => page.getByRole('button', { name: 'Keep', exact: true })),
    PREGAME_TIMEOUT_MS,
  );
}

test('best-of-three game 1 goes through sideboarding into a seeded game 2', async ({ browser }) => {
  const gameName = `${GAME_NAME_PREFIX} ${Date.now()}`;
  const aliceContext = await browser.newContext();
  const bobContext = await browser.newContext();
  const alice = await aliceContext.newPage();
  const bob = await bobContext.newPage();
  const players = [alice, bob];

  await Promise.all(players.map((page) => page.goto('/')));
  await Promise.all(players.map((page) => page.waitForLoadState('networkidle')));
  await expect(alice.getByRole('heading', { name: /Lobby$/ })).toBeVisible();

  await alice.getByLabel('Game Name', { exact: true }).fill(gameName);
  await alice.getByLabel('Player Name', { exact: true }).fill(ALICE);
  await chooseDeck(alice, BOROS_PRESET);
  await alice.getByLabel('Time bank', { exact: true }).selectOption({ label: '10 minutes each' });
  await alice.getByLabel('Match', { exact: true }).selectOption({ label: 'Match, best of three' });
  await alice.getByRole('button', { name: 'Create Game', exact: true }).click();
  await expect(alice.getByRole('heading', { name: 'Waiting Room' })).toBeVisible();

  // Bob joins from the invite link, which opens the join dialog for the game.
  const invite = await alice.getByRole('textbox', { name: 'Invite link' }).inputValue();
  await bob.goto(invite);
  const joinDialog = bob.getByRole('dialog', { name: 'Join Game' });
  await joinDialog.getByLabel('Player Name', { exact: true }).fill(BOB);
  await chooseDeck(joinDialog, TRON_PRESET);
  await joinDialog.getByRole('button', { name: 'Join', exact: true }).click();
  await expect(bob.getByRole('heading', { name: 'Waiting Room' })).toBeVisible();

  for (const page of players) {
    await page.getByRole('button', { name: 'I am ready', exact: true }).click();
  }
  await reachMainPhase(alice, bob, GAME_ONE_HANDS);
  await expect(gameLog(alice)).toContainText('Turn 1, Alice: precombat main phase');
  await expect(matchScore(alice, 'Alice 0 - Bob 0')).toBeVisible();

  // Alice concedes game 1. Bob wins it, and both sides get the sideboarding screen.
  await alice.getByRole('button', { name: 'More actions', exact: true }).click();
  await alice.getByRole('button', { name: 'Concede', exact: true }).click();
  const concedeDialog = alice.getByRole('dialog', { name: 'Concede game?' });
  await concedeDialog.getByRole('button', { name: 'Concede', exact: true }).click();

  for (const page of players) {
    const sideboarding = page.getByRole('dialog', { name: 'Sideboarding' });
    await expect(sideboarding).toBeVisible();
    await expect(sideboarding.getByRole('heading', { name: 'Sideboarding for game 2' })).toBeVisible();
    await expect(sideboarding).toContainText('The match stands at Alice 0 - Bob 1.');
  }

  // The loser chooses. Alice plays first in game 2, and both decks go in.
  const aliceSideboarding = alice.getByRole('dialog', { name: 'Sideboarding' });
  await expect(aliceSideboarding).toContainText('You lost the last game, so you choose:');
  await aliceSideboarding.getByRole('button', { name: 'To sideboard: Lightning Bolt' }).click();
  await aliceSideboarding.getByRole('button', { name: 'To main deck: Blood Moon' }).click();
  await aliceSideboarding.getByRole('button', { name: 'Play first', exact: true }).click();
  await aliceSideboarding.getByRole('button', { name: 'Submit deck', exact: true }).click();
  await bob.getByRole('dialog', { name: 'Sideboarding' }).getByRole('button', { name: 'Submit deck', exact: true }).click();

  // The next game starts when both decks and the choice are in. The rematch
  // lobby waits for both players to press ready before the opening hands.
  const openingHandAlice = alice.getByRole('heading', { name: 'Opening Hand' });
  await clickUntil(
    openingHandAlice,
    players.map((page) => page.getByRole('button', { name: 'I am ready', exact: true })),
    MATCH_TIMEOUT_MS,
  );
  await expect(alice.getByRole('heading', { name: 'Opening Hand' })).toBeVisible();
  await expect(bob.getByRole('heading', { name: 'Opening Hand' })).toBeVisible();
  await expect(matchScore(alice, 'Alice 0 - Bob 1')).toBeVisible();

  const openingAlice = alice.getByRole('heading', { name: 'Opening Hand' });
  await clickUntil(
    alice.locator('.turn-guide').getByText(MAIN_PHASE_HINT),
    players.map((page) => page.getByRole('button', { name: 'Keep', exact: true })),
    PREGAME_TIMEOUT_MS,
  );
  await expect(openingAlice).toBeHidden();

  await expect(gameLog(alice)).toContainText('Turn 1, Alice: precombat main phase');
  await expect(gameLog(bob)).toContainText('Turn 1, Alice: precombat main phase');
  await expect(matchScore(bob, 'Alice 0 - Bob 1')).toBeVisible();

  await aliceContext.close();
  await bobContext.close();
});
