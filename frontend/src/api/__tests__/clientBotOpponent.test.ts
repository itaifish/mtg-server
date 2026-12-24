import { beforeEach, describe, expect, it, vi } from 'vitest';
import { MtgApiClient } from '../client';
import { forgetAllPlayerTokens } from '../playerTokens';
import { GameFormat } from '@/types/enums';

const BASE_URL = 'http://localhost:13734';
const DECK = [{ cardName: 'Mountain', count: 60 }];
const BOT_DECK = [{ cardName: 'Island', count: 60 }];
const BOT_SIDEBOARD = [{ cardName: 'Negate', count: 2 }];

function mockFetchOk(body: unknown) {
  return vi.spyOn(globalThis, 'fetch').mockResolvedValue({
    ok: true,
    json: () => Promise.resolve(body),
  } as Response);
}

function sentBody(spy: ReturnType<typeof mockFetchOk>): Record<string, unknown> {
  const init = spy.mock.calls[0][1];
  return JSON.parse(String(init?.body));
}

describe('MtgApiClient and the bot opponent', () => {
  let client: MtgApiClient;

  beforeEach(() => {
    vi.restoreAllMocks();
    forgetAllPlayerTokens();
    client = new MtgApiClient({ baseUrl: BASE_URL });
  });

  it('reads whether the server offers the bot', async () => {
    const answer = { available: false, unavailableReason: 'no model', trainedDeckIds: ['ruby-storm'] };
    const spy = mockFetchOk(answer);

    expect(await client.getBotOpponent()).toEqual(answer);
    expect(spy).toHaveBeenCalledWith(`${BASE_URL}/bot-opponent`, expect.objectContaining({ method: 'GET' }));
  });

  it('sends the bot deck when a game is created against the bot', async () => {
    const spy = mockFetchOk({ gameId: 'g1', playerId: 'p1', playerToken: 't1' });

    await client.createGame({
      format: GameFormat.MODERN,
      gameName: 'Against the bot',
      playerName: 'Alice',
      decklist: DECK,
      botOpponent: { decklist: BOT_DECK, sideboard: BOT_SIDEBOARD },
    });

    expect(sentBody(spy).botOpponent).toEqual({ decklist: BOT_DECK, sideboard: BOT_SIDEBOARD });
  });

  it('sends no bot member for a game between people', async () => {
    const spy = mockFetchOk({ gameId: 'g1', playerId: 'p1', playerToken: 't1' });

    await client.createGame({ format: GameFormat.MODERN, gameName: 'Friends', playerName: 'Alice', decklist: DECK });

    expect(sentBody(spy)).not.toHaveProperty('botOpponent');
  });
});
