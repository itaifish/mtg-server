import { expect, test, type Locator, type Page } from '@playwright/test';
import { expectOpeningHands, requireGameSeed, type OpeningHands } from './support/game';

/** Alice opens with Sacred Foundry. */
const GAME_SEED = 4;
const GAME_NAME_PREFIX = 'Seeded e2e';
const ALICE = 'Alice';
const BOB = 'Bob';
const BOROS_PRESET = 'Preset: Boros Energy (caquaa)';
const TRON_PRESET = 'Preset: Eldrazi Tron (Jumba)';
const ALICE_LAND = 'Sacred Foundry';
const BOB_LAND = 'Swamp';
const PAY_LIFE_PROMPT = 'Pay 2 life?';
const ALICE_DECIDING_HINT = `Waiting for ${ALICE} to make a choice.`;
const YES_SHORTCUT = '1';
const STARTING_LIFE = 20;
const SHOCK_LAND_LIFE_COST = 2;
const MAIN_PHASE_HINT = /^Your turn: main phase\./;
const TURN_FOUR_LOG = 'Turn 4, Bob:';
const PASS_CLICK_TIMEOUT_MS = 2_000;
const TURN_TIMEOUT_MS = 120_000;
const PREGAME_TIMEOUT_MS = 60_000;
const POLL_INTERVALS_MS = [250, 500, 1_000];

const OPENING_HANDS: OpeningHands = { seed: GAME_SEED, alice: [ALICE_LAND] };

requireGameSeed(GAME_SEED);

function gameLog(page: Page): Locator {
  return page.getByRole('log', { name: 'Game events' });
}

function mainPhaseHint(page: Page): Locator {
  return page.locator('.turn-guide').getByText(MAIN_PHASE_HINT);
}

function lifeTotal(page: Page, life: number): Locator {
  return page.getByLabel(`Life total: ${life}`);
}

async function isShown(locator: Locator): Promise<boolean> {
  return locator.isVisible().catch(() => false);
}

/**
 * Presses the first button that is on screen, and repeats until `done` shows.
 * The page refuses a click made on a state the server has moved past, so a
 * repeated click cannot act twice.
 */
async function clickUntil(done: Locator, buttons: Locator[], timeout: number): Promise<void> {
  await expect
    .poll(
      async () => {
        if (await isShown(done)) return true;
        for (const button of buttons) {
          if (await isShown(button)) {
            // The game can move on between the check and the click.
            await button.click({ timeout: PASS_CLICK_TIMEOUT_MS }).catch(() => undefined);
            break;
          }
        }
        return false;
      },
      { timeout, intervals: POLL_INTERVALS_MS },
    )
    .toBe(true);
}

/** The player passes priority each time the game stops for them, until `done` shows. */
async function passUntil(done: Locator, passer: Page): Promise<void> {
  const pass = passer.getByRole('button', { name: 'Pass Priority', exact: true });
  await clickUntil(done, [pass], TURN_TIMEOUT_MS);
}

async function chooseDeck(scope: Page | Locator, preset: string): Promise<void> {
  await scope.getByLabel('Deck', { exact: true }).selectOption({ label: preset });
  await expect(scope.getByText(/cards, \d+ in the sideboard/)).toBeVisible();
}

/** Plays a land from the Actions list with the keyboard. */
async function playLand(page: Page, land: string): Promise<void> {
  const button = page.getByRole('region', { name: 'Actions' }).getByRole('button', { name: `Play ${land}` });
  await expect(button).toBeVisible();
  await button.focus();
  await page.keyboard.press('Enter');
}

test('two browsers play three seeded turns, answer a decision and concede', async ({ browser }) => {
  const gameName = `${GAME_NAME_PREFIX} ${Date.now()}`;
  const aliceContext = await browser.newContext();
  const bobContext = await browser.newContext();
  const alice = await aliceContext.newPage();
  const bob = await bobContext.newPage();
  const players = [alice, bob];

  await Promise.all(players.map((page) => page.goto('/')));
  await Promise.all(players.map((page) => page.waitForLoadState('networkidle')));
  for (const page of players) {
    await expect(page.getByRole('heading', { name: /Lobby$/ })).toBeVisible();
  }

  await alice.getByLabel('Game Name', { exact: true }).fill(gameName);
  await alice.getByLabel('Player Name', { exact: true }).fill(ALICE);
  await chooseDeck(alice, BOROS_PRESET);
  await alice.getByRole('button', { name: 'Create Game', exact: true }).click();
  await expect(alice.getByRole('heading', { name: 'Waiting Room' })).toBeVisible();

  await bob.getByRole('button', { name: `Join ${gameName}` }).click();
  const joinDialog = bob.getByRole('dialog', { name: 'Join Game' });
  await joinDialog.getByLabel('Player Name', { exact: true }).fill(BOB);
  await chooseDeck(joinDialog, TRON_PRESET);
  await joinDialog.getByRole('button', { name: 'Join', exact: true }).click();
  await expect(bob.getByRole('heading', { name: 'Waiting Room' })).toBeVisible();

  for (const page of players) {
    await page.getByRole('button', { name: 'I am ready', exact: true }).click();
  }

  // The server picks who chooses the play order. Alice goes first either way.
  const openingHand = alice.getByRole('heading', { name: 'Opening Hand' });
  await clickUntil(
    openingHand,
    [
      alice.getByRole('button', { name: 'I go first', exact: true }),
      bob.getByRole('button', { name: `${ALICE} goes first`, exact: true }),
    ],
    PREGAME_TIMEOUT_MS,
  );
  await expect(alice.getByRole('heading', { name: 'Opening Hand' })).toBeVisible();
  await expect(bob.getByRole('heading', { name: 'Opening Hand' })).toBeVisible();
  await expectOpeningHands(alice, bob, OPENING_HANDS);

  // Each keep changes the game, and the page refuses a keep made on the state
  // before the other player's keep. The second keep is pressed again then.
  await clickUntil(
    mainPhaseHint(alice),
    players.map((page) => page.getByRole('button', { name: 'Keep', exact: true })),
    PREGAME_TIMEOUT_MS,
  );
  for (const page of players) {
    await expect(lifeTotal(page, STARTING_LIFE)).toHaveCount(players.length);
  }

  await expect(gameLog(alice)).toContainText('Turn 1, Alice: precombat main phase');
  await playLand(alice, ALICE_LAND);
  const decision = alice.getByRole('dialog', { name: 'Game decision' });
  await expect(decision).toContainText(PAY_LIFE_PROMPT);
  await expect(bob.locator('.turn-guide')).toContainText(ALICE_DECIDING_HINT);
  await expect(decision.getByRole('button', { name: 'Yes' })).toHaveAttribute('aria-keyshortcuts', YES_SHORTCUT);
  await alice.keyboard.press(YES_SHORTCUT);
  await expect(decision).toBeHidden();
  for (const page of players) {
    await expect(gameLog(page)).toContainText(`Alice played ${ALICE_LAND}`);
    await expect(lifeTotal(page, STARTING_LIFE - SHOCK_LAND_LIFE_COST)).toBeVisible();
    await expect(lifeTotal(page, STARTING_LIFE)).toBeVisible();
  }

  await passUntil(mainPhaseHint(bob), alice);
  await expect(gameLog(bob)).toContainText('Turn 2, Bob: precombat main phase');
  await playLand(bob, BOB_LAND);
  for (const page of players) {
    await expect(gameLog(page)).toContainText(`Bob played ${BOB_LAND}`);
  }

  await passUntil(mainPhaseHint(alice), bob);
  await expect(gameLog(alice)).toContainText('Turn 3, Alice: precombat main phase');

  await passUntil(gameLog(alice).getByText(TURN_FOUR_LOG).first(), alice);
  for (const page of players) {
    await expect(gameLog(page).getByText(TURN_FOUR_LOG).first()).toBeVisible();
    await expect(lifeTotal(page, STARTING_LIFE - SHOCK_LAND_LIFE_COST)).toBeVisible();
    await expect(lifeTotal(page, STARTING_LIFE)).toBeVisible();
  }

  await alice.getByRole('button', { name: 'More actions', exact: true }).click();
  await alice.getByRole('button', { name: 'Concede', exact: true }).click();
  const concedeDialog = alice.getByRole('dialog', { name: 'Concede game?' });
  await concedeDialog.getByRole('button', { name: 'Concede', exact: true }).click();

  for (const page of players) {
    const gameOver = page.getByRole('dialog', { name: 'Game over' });
    await expect(gameOver.getByRole('heading', { name: 'Game Over' })).toBeVisible();
    await expect(gameOver).toContainText(`${BOB} wins!`);
  }
  await expect(alice.getByRole('dialog', { name: 'Game over' })).toContainText('You lost.');
  await expect(bob.getByRole('dialog', { name: 'Game over' })).toContainText('You won!');

  await aliceContext.close();
  await bobContext.close();
});
