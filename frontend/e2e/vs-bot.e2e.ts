import { join } from 'node:path';
import { expect, test, type Page } from '@playwright/test';
import { ALICE, clickUntil, gameLog, requireGameSeed } from './support/game';

/**
 * Any seed works: the spec follows no line of play. `run-local.sh` reads the seed from this
 * line, so it stays outside `VS_BOT`.
 */
const GAME_SEED = 4;
const VS_BOT = {
  gameNamePrefix: 'Vs bot e2e',
  botOpponentPath: '/api/bot-opponent',
  lobbyHeading: /Lobby$/,
  gameNameLabel: 'Game Name',
  playerNameLabel: 'Player Name',
  deckLabel: 'Deck',
  playVsBotLabel: 'Play vs bot',
  botDeckLabel: "Bot's deck",
  createLabel: 'Create Game',
  startLabel: 'Start game vs bot',
  trainedHint: /trained only on games between Ruby Storm and Esper Goryo's/,
  deckSize: /cards, \d+ in the sideboard/,
  goFirstLabel: 'I go first',
  openingHandHeading: 'Opening Hand',
  keepLabel: 'Keep',
  gamePath: /\/game\//,
  firstTurnLog: /^Turn 1, /,
  botName: 'Trained bot',
  trainedSuffix: ' (bot trained on this deck)',
  personDeck: "Preset: Esper Goryo's",
  botDeck: 'Preset: Ruby Storm',
  untrainedDeck: 'Preset: Burn',
  pregameTimeoutMs: 60_000,
  /**
   * CI and the pipeline set this variable to this value for a server that has the model. A
   * server whose model did not load then fails here.
   */
  botExpected: { envVar: 'EXPECT_BOT_OPPONENT', value: '1' },
} as const;
const botIsExpected = process.env[VS_BOT.botExpected.envVar] === VS_BOT.botExpected.value;
/** When set, the spec saves pictures of the lobby and of the game there. */
const SCREENSHOT_DIR = process.env.E2E_SCREENSHOT_DIR;
const SCREENSHOTS = {
  lobby: 'play-vs-bot-lobby.png',
  lobbyUnavailable: 'play-vs-bot-unavailable.png',
  game: 'play-vs-bot-game.png',
} as const satisfies Record<string, string>;

interface BotOpponent {
  available: boolean;
  unavailableReason?: string;
  trainedDeckIds: string[];
}

requireGameSeed(GAME_SEED);

/** The label of a preset deck the bot was trained on. */
function trained(deck: string): string {
  return `${deck}${VS_BOT.trainedSuffix}`;
}

async function botOpponent(page: Page): Promise<BotOpponent> {
  const response = await page.request.get(VS_BOT.botOpponentPath);
  expect(response.ok()).toBe(true);
  return (await response.json()) as BotOpponent;
}

async function openLobby(page: Page): Promise<void> {
  await page.goto('/');
  await expect(page.getByRole('heading', { name: VS_BOT.lobbyHeading })).toBeVisible();
}

async function screenshot(page: Page, name: string): Promise<void> {
  if (SCREENSHOT_DIR) await page.screenshot({ path: join(SCREENSHOT_DIR, name), fullPage: true });
}

test('the lobby turns the bot option off and says why when the server has no model', async ({ page }) => {
  await openLobby(page);
  const offered = await botOpponent(page);
  test.skip(offered.available, 'this server offers the bot opponent');

  const checkbox = page.getByLabel(VS_BOT.playVsBotLabel, { exact: true });
  await expect(page.getByText(offered.unavailableReason ?? '', { exact: true })).toBeVisible();
  await expect(checkbox).toBeDisabled();
  await expect(checkbox).not.toBeChecked();
  await expect(page.getByLabel(VS_BOT.botDeckLabel, { exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: VS_BOT.createLabel, exact: true })).toBeVisible();
  await screenshot(page, SCREENSHOTS.lobbyUnavailable);
});

test('a person starts a game against the bot from the lobby and the bot plays its seat', async ({ page }) => {
  await openLobby(page);
  const offered = await botOpponent(page);
  if (botIsExpected) expect(offered).toMatchObject({ available: true });
  test.skip(!offered.available, 'this server offers no bot opponent');

  await page.getByLabel(VS_BOT.gameNameLabel, { exact: true }).fill(`${VS_BOT.gameNamePrefix} ${Date.now()}`);
  await page.getByLabel(VS_BOT.playerNameLabel, { exact: true }).fill(ALICE);
  await page.getByLabel(VS_BOT.playVsBotLabel, { exact: true }).check();
  await expect(page.getByText(VS_BOT.trainedHint)).toBeVisible();

  const personDeck = page.getByLabel(VS_BOT.deckLabel, { exact: true });
  const botDeck = page.getByLabel(VS_BOT.botDeckLabel, { exact: true });
  await expect(botDeck.getByRole('option', { name: VS_BOT.untrainedDeck, exact: true })).toBeAttached();
  await personDeck.selectOption({ label: trained(VS_BOT.personDeck) });
  await botDeck.selectOption({ label: trained(VS_BOT.botDeck) });
  await expect(page.getByText(VS_BOT.deckSize)).toHaveCount(2);
  await screenshot(page, SCREENSHOTS.lobby);
  await page.getByRole('button', { name: VS_BOT.startLabel, exact: true }).click();

  // No second player readies up: the game starts with the bot seated. The
  // bot picks to go first when the choice is its to make.
  await clickUntil(
    page.getByRole('heading', { name: VS_BOT.openingHandHeading }),
    [page.getByRole('button', { name: VS_BOT.goFirstLabel, exact: true })],
    VS_BOT.pregameTimeoutMs,
  );
  await expect(page).toHaveURL(VS_BOT.gamePath);
  await expect(page.getByText(VS_BOT.botName).first()).toBeVisible();

  // The bot keeps or mulligans without a request from anyone, so the game
  // reaches its first turn once the person keeps.
  await clickUntil(
    gameLog(page).getByText(VS_BOT.firstTurnLog).first(),
    [page.getByRole('button', { name: VS_BOT.keepLabel, exact: true })],
    VS_BOT.pregameTimeoutMs,
  );
  await screenshot(page, SCREENSHOTS.game);
});
