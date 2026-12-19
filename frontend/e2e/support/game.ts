import { expect, test, type Browser, type BrowserContext, type Locator, type Page } from '@playwright/test';
import { expectOpeningHand, type OpeningHands } from './openingHand';

export type { OpeningHands } from './openingHand';

export const ALICE = 'Alice';
export const BOB = 'Bob';

export const PRESETS = {
  borosEnergy: 'Preset: Boros Energy (caquaa)',
  eldraziTron: 'Preset: Eldrazi Tron (Jumba)',
  rakdosDelirium: 'Preset: Rakdos Delirium',
  azoriusControl: 'Preset: Azorius Control',
  izzetProwess: 'Preset: Izzet Prowess',
  esperBlink: 'Preset: Esper Blink',
  dimirControl: 'Preset: Dimir Control',
  rubyStorm: 'Preset: Ruby Storm',
  domainZoo: 'Preset: Domain Zoo',
} as const satisfies Record<string, string>;

export const MAIN_PHASE_HINT = /^Your turn: main phase\./;
const PREGAME_TIMEOUT_MS = 60_000;
const TURN_TIMEOUT_MS = 120_000;
const CLICK_TIMEOUT_MS = 2_000;
const POLL_INTERVALS_MS = [250, 500, 1_000];
const NOTHING_SELECTED = 'Selected 0.';
const TURN_NUMBER = /^Turn (\d+)$/;
const YES_BUTTON = /^Yes(,|$)/;
const NO_BUTTON = /^No(,|$)/;
const SEED_ENV_VARS = ['E2E_GAME_SEED', 'MTG_GAME_SEED'] as const;

/**
 * The seed the game server shuffles every new game with, as `run-local.sh`
 * or the CI job passes it to Playwright. `undefined` when none is set.
 */
export function serverGameSeed(): number | undefined {
  const value = SEED_ENV_VARS.map((name) => process.env[name]).find((seed) => seed !== undefined);
  return value === undefined ? undefined : Number(value);
}

/**
 * Skips the tests of a spec file unless the server deals the games of `seed`.
 * The steps of a seeded test follow the cards that seed deals, so another seed
 * would only fail them.
 */
export function requireGameSeed(seed: number): void {
  test.skip(serverGameSeed() !== seed, `the server must run with MTG_GAME_SEED=${seed}`);
}

export function gameLog(page: Page): Locator {
  return page.getByRole('log', { name: 'Game events' });
}

export function stack(page: Page): Locator {
  return page.getByRole('region', { name: 'Stack' });
}

export function actions(page: Page): Locator {
  return page.getByRole('region', { name: 'Actions' });
}

export function decision(page: Page): Locator {
  return page.getByRole('dialog', { name: 'Game decision' });
}

export function lifeTotal(page: Page, life: number): Locator {
  return page.getByLabel(`Life total: ${life}`);
}

/** The graveyard button of a player's panel, when it shows `count` cards. */
export function graveyard(page: Page, player: string, count: number): Locator {
  return page
    .getByRole('group', { name: new RegExp(`^${escapeRegExp(player)}(,|$)`) })
    .getByRole('button', { name: `Graveyard ${count}`, exact: true });
}

export function mainPhaseHint(page: Page): Locator {
  return page.locator('.turn-guide').getByText(MAIN_PHASE_HINT);
}

/** The log line that opens the precombat main phase of a turn. */
export function mainPhaseLog(turn: number, player: string): string {
  return `Turn ${turn}, ${player}: precombat main phase`;
}

async function isShown(locator: Locator): Promise<boolean> {
  return locator.isVisible().catch(() => false);
}

/**
 * Presses the first button that is on screen, and repeats until `done` shows.
 * The page refuses a click made on a state the server has moved past, so a
 * repeated click cannot act twice.
 */
export async function clickUntil(done: Locator, buttons: Locator[], timeout = TURN_TIMEOUT_MS): Promise<void> {
  await expect
    .poll(
      async () => {
        if (await isShown(done)) return true;
        for (const button of buttons) {
          if (await isShown(button)) {
            // The game can move on between the check and the click.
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

/** The status that tells the player they have priority. */
export function hasPriority(page: Page): Locator {
  return page.getByRole('status').filter({ hasText: 'You have priority' }).first();
}

export function passButton(page: Page): Locator {
  return page.getByRole('button', { name: 'Pass Priority', exact: true });
}

/**
 * The buttons that move the game on for a player without playing anything:
 * declaring no attackers and passing priority.
 */
function moveOnButtons(page: Page): Locator[] {
  return [
    page.getByRole('dialog', { name: 'Declare attackers?' }).getByRole('button', { name: 'Declare Attackers', exact: true }),
    page.getByRole('button', { name: 'Confirm Attackers (0)', exact: true }),
    passButton(page),
  ];
}

/** Each listed player moves the game on whenever it stops for them, until `done` shows. */
export async function passUntil(done: Locator, ...passers: Page[]): Promise<void> {
  await clickUntil(done, passers.flatMap(moveOnButtons));
}

/** The turn number the page shows. */
async function shownTurn(page: Page): Promise<number> {
  const text = await page.getByText(TURN_NUMBER).first().textContent({ timeout: CLICK_TIMEOUT_MS }).catch(() => null);
  return Number(text?.match(TURN_NUMBER)?.[1] ?? 0);
}

/**
 * Moves the game on for both players until `player` has priority in the
 * precombat main phase of `turn`. The buttons of `player` are left alone once
 * the page shows that turn: "Skip idle steps" stops in the main phase by
 * itself, and a pass pressed there would skip it.
 */
export async function passToMainPhase(players: Page[], player: Page, turn: number): Promise<void> {
  await expect
    .poll(
      async () => {
        if ((await shownTurn(player)) === turn && (await isShown(mainPhaseHint(player)))) return true;
        for (const page of players) {
          if (page === player && (await shownTurn(page)) >= turn) continue;
          for (const button of moveOnButtons(page)) {
            if (await isShown(button)) {
              // The game can move on between the check and the click.
              await button.click({ timeout: CLICK_TIMEOUT_MS }).catch(() => undefined);
              return false;
            }
          }
        }
        return false;
      },
      { timeout: TURN_TIMEOUT_MS, intervals: POLL_INTERVALS_MS },
    )
    .toBe(true);
}

async function chooseDeck(scope: Page | Locator, preset: string): Promise<void> {
  await scope.getByLabel('Deck', { exact: true }).selectOption({ label: preset });
  await expect(scope.getByText(/cards, \d+ in the sideboard/)).toBeVisible();
}

export interface SeededGame {
  alice: Page;
  bob: Page;
  players: Page[];
  close: () => Promise<void>;
}

/**
 * Where `startSeededGame` stops before the first turn: `openingHands` while
 * both players decide on their opening hands, `openingHandActions` after both
 * hands are kept, while opening-hand actions are offered.
 */
export type PregameStop = 'openingHands' | 'openingHandActions';

export interface StartSeededGameOptions {
  stopAt?: PregameStop;
  /** Runs on each player's browser context before its page opens. */
  prepareContext?: (context: BrowserContext) => Promise<void>;
}

/** Checks each opening hand `hands` lists, on the page of that player. */
export async function expectOpeningHands(alice: Page, bob: Page, hands: OpeningHands): Promise<void> {
  if (hands.alice) await expectOpeningHand(alice, ALICE, hands.seed, hands.alice);
  if (hands.bob) await expectOpeningHand(bob, BOB, hands.seed, hands.bob);
}

/**
 * Opens a page for each player, seats Alice and Bob with the presets, checks
 * the opening hands the spec needs, and keeps them. Alice takes the first
 * turn, and the game is in her first precombat main phase when this returns,
 * unless `options.stopAt` names an earlier stop.
 */
export async function startSeededGame(
  browser: Browser,
  gameName: string,
  alicePreset: string,
  bobPreset: string,
  hands: OpeningHands,
  options: StartSeededGameOptions = {},
): Promise<SeededGame> {
  const contexts: BrowserContext[] = [await browser.newContext(), await browser.newContext()];
  if (options.prepareContext) await Promise.all(contexts.map(options.prepareContext));
  const [alice, bob] = await Promise.all(contexts.map((context) => context.newPage()));
  const players = [alice, bob];

  await Promise.all(players.map((page) => page.goto('/')));
  await Promise.all(players.map((page) => page.waitForLoadState('networkidle')));
  for (const page of players) {
    await expect(page.getByRole('heading', { name: /Lobby$/ })).toBeVisible();
  }

  await alice.getByLabel('Game Name', { exact: true }).fill(gameName);
  await alice.getByLabel('Player Name', { exact: true }).fill(ALICE);
  await chooseDeck(alice, alicePreset);
  await alice.getByRole('button', { name: 'Create Game', exact: true }).click();
  await expect(alice.getByRole('heading', { name: 'Waiting Room' })).toBeVisible();

  await bob.getByRole('button', { name: `Join ${gameName}` }).click();
  const joinDialog = bob.getByRole('dialog', { name: 'Join Game' });
  await joinDialog.getByLabel('Player Name', { exact: true }).fill(BOB);
  await chooseDeck(joinDialog, bobPreset);
  await joinDialog.getByRole('button', { name: 'Join', exact: true }).click();
  await expect(bob.getByRole('heading', { name: 'Waiting Room' })).toBeVisible();

  for (const page of players) {
    await page.getByRole('button', { name: 'I am ready', exact: true }).click();
  }

  // The seed picks who chooses the play order. Alice goes first either way.
  await clickUntil(
    alice.getByRole('heading', { name: 'Opening Hand' }),
    [
      alice.getByRole('button', { name: 'I go first', exact: true }),
      bob.getByRole('button', { name: `${ALICE} goes first`, exact: true }),
    ],
    PREGAME_TIMEOUT_MS,
  );
  await expectOpeningHands(alice, bob, hands);
  const close = async () => {
    await Promise.all(contexts.map((context) => context.close()));
  };
  if (options.stopAt === 'openingHands') return { alice, bob, players, close };

  // The page refuses a keep made on the state before the other player's keep,
  // so the second keep is pressed again then.
  const keepButtons = players.map((page) => page.getByRole('button', { name: 'Keep', exact: true }));
  if (options.stopAt === 'openingHandActions') {
    await clickUntil(
      alice.getByRole('region', { name: 'Opening hand' }),
      keepButtons,
      PREGAME_TIMEOUT_MS,
    );
    return { alice, bob, players, close };
  }
  await clickUntil(mainPhaseHint(alice), keepButtons, PREGAME_TIMEOUT_MS);
  await expect(gameLog(alice)).toContainText(mainPhaseLog(1, ALICE));

  return { alice, bob, players, close };
}

/** Plays a land from the Actions list. */
export async function playLand(page: Page, land: string): Promise<void> {
  await actions(page).getByRole('button', { name: new RegExp(`^Play ${escapeRegExp(land)}`) }).click();
}

/** Answers the yes or no question of a decision, such as a shock land's life payment. */
export async function answerYesNo(page: Page, prompt: string | RegExp, yes: boolean): Promise<void> {
  const dialog = decision(page);
  await expect(dialog).toContainText(prompt);
  // A button can add what the answer does, as in "Yes, pay".
  await dialog.getByRole('button', { name: yes ? YES_BUTTON : NO_BUTTON }).click();
  await expect(dialog).toBeHidden();
}

/** Picks one option of a decision that asks for one object, such as a color or a card. */
export async function chooseOne(page: Page, prompt: string, option: string): Promise<void> {
  const dialog = decision(page);
  await expect(dialog).toContainText(prompt);
  // A dialog answered a moment ago still shows its pick until the next decision replaces it.
  await expect(dialog).toContainText(NOTHING_SELECTED);
  await dialog.getByRole('button', { name: option, exact: true }).click();
  await dialog.getByRole('button', { name: 'Confirm (1)', exact: true }).click();
}

/** Starts casting a spell from the Actions list. Several copies share one button. */
export async function startCast(page: Page, card: string): Promise<void> {
  await actions(page).getByRole('button', { name: new RegExp(`^Cast ${escapeRegExp(card)}`) }).click();
}

/** The casting overlay of a spell or ability. */
export function castingFrame(page: Page, card: string): Locator {
  return page.getByRole('group', { name: new RegExp(`^(Casting: |Activating )${escapeRegExp(card)}`) });
}

/**
 * Pays for the spell being cast: from the mana pool when it covers the cost,
 * by tapping lands otherwise. A spell with targets then waits for them.
 */
export async function pay(page: Page, card: string): Promise<void> {
  const frame = castingFrame(page, card);
  const autoPay = frame.getByRole('button', { name: 'Pay automatically', exact: true });
  const fromPool = frame.getByRole('button', { name: /^(Cast|Choose Targets)$/ });
  await expect(autoPay.or(fromPool).first()).toBeVisible();
  if (await isShown(autoPay)) {
    await autoPay.click();
  } else {
    await fromPool.click();
  }
}

/**
 * Turns off "Skip idle steps". It passes on the opponent's turn while the
 * stack is empty, and whenever the player cannot pay for anything, so a test
 * that needs the player to act or to keep a spell on the stack turns it off.
 */
export async function stopSkippingIdleSteps(page: Page): Promise<void> {
  const skip = page.getByRole('button', { name: 'Skip idle steps', exact: true });
  await skip.click();
  await expect(skip).toHaveAttribute('aria-pressed', 'false');
}

/**
 * Keeps priority after the next cast, so the spell stays on the stack until
 * the player passes. "Skip idle steps" leaves a held spell alone.
 */
export async function holdPriority(page: Page): Promise<void> {
  await page.getByRole('button', { name: 'Hold Priority', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Holding Priority', exact: true })).toHaveAttribute('aria-pressed', 'true');
}

/** Opens "Pass Until…" and picks a stop, such as "Stack is empty". */
export async function passPriorityUntil(page: Page, stop: string): Promise<void> {
  await page.getByRole('button', { name: 'Pass Until…', exact: true }).click();
  await page.getByRole('group', { name: 'Pass priority until' }).getByRole('button', { name: stop, exact: true }).click();
}

/** The button that opens the cards in exile, when it shows `count` cards. */
export function exile(page: Page, count: number): Locator {
  return page.getByRole('button', { name: `Exile ${count}`, exact: true });
}

/** Concedes for `page`, and checks that both players see the result. */
export async function concede(page: Page, players: Page[], winner: string): Promise<void> {
  await page.getByRole('button', { name: 'More actions', exact: true }).click();
  await page.getByRole('button', { name: 'Concede', exact: true }).click();
  await page.getByRole('dialog', { name: 'Concede game?' }).getByRole('button', { name: 'Concede', exact: true }).click();
  for (const player of players) {
    await expect(player.getByRole('dialog', { name: 'Game over' })).toContainText(`${winner} wins!`);
  }
}

function escapeRegExp(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}
