import { expect, test, type BrowserContext, type Page } from '@playwright/test';
import { fakeScryfall, type FakeScryfall } from './support/fakeScryfall';
import { PRESETS, clickUntil, requireGameSeed, startSeededGame } from './support/game';

/** Any seed works: the spec checks the images of whatever hands it deals. */
const GAME_SEED = 4;
const GAME_NAME_PREFIX = 'Card images e2e';
const MULLIGANS = 2;
const HAND_SIZE = 7;
const IMAGES_TIMEOUT_MS = 30_000;
const HAND_CARD = 'button[data-hand-card]';

requireGameSeed(GAME_SEED);

/** The number of hand cards on `page` whose image has loaded. */
async function loadedHandImages(page: Page): Promise<number> {
  const cards = page.getByRole('region', { name: 'Mulligan decision' }).locator(HAND_CARD);
  const loaded = await cards.evaluateAll((buttons) =>
    buttons.map((button) => {
      const image = button.querySelector('img');
      return image !== null && image.complete && image.naturalWidth > 0;
    }),
  );
  return loaded.filter(Boolean).length;
}

async function expectHandImagesLoad(players: Page[]): Promise<void> {
  for (const page of players) {
    await expect.poll(() => loadedHandImages(page), { timeout: IMAGES_TIMEOUT_MS }).toBe(HAND_SIZE);
  }
}

function repeated(names: string[]): string[] {
  return names.filter((name, index) => names.indexOf(name) !== index);
}

test('every card image of each hand loads after mulligans, within Scryfall\'s rate limit', async ({ browser }) => {
  const fakes: FakeScryfall[] = [];
  const { players, close } = await startSeededGame(
    browser,
    `${GAME_NAME_PREFIX} ${Date.now()}`,
    PRESETS.domainZoo,
    PRESETS.azoriusControl,
    { seed: GAME_SEED },
    {
      stopAt: 'openingHands',
      prepareContext: async (context: BrowserContext) => {
        fakes.push(await fakeScryfall(context));
      },
    },
  );

  await expectHandImagesLoad(players);
  for (let mulligan = 1; mulligan <= MULLIGANS; mulligan++) {
    // The players decide in turn, and the page refuses a mulligan made before the other player's.
    for (const page of players) {
      await clickUntil(
        page.getByText(`Mulliganed ${mulligan} time`),
        [page.getByRole('button', { name: 'Mulligan', exact: true })],
      );
    }
    await expectHandImagesLoad(players);
  }

  for (const fake of fakes) {
    expect(fake.refused, 'Scryfall refused requests for going over its rate limit').toEqual([]);
    expect(repeated(fake.served), 'a card image was downloaded more than once').toEqual([]);
  }
  await close();
});
