import { beforeEach, describe, expect, it, vi } from 'vitest';
import { forgetAllPlayerTokens, rememberPlayerToken } from '../../api/playerTokens';
import { useLobbyStore } from '../lobbyStore';
import type { MtgApiClient } from '../../api/client';
import { GameFormat } from '../../types/enums';

const DECK = [{ cardName: 'Mountain', count: 20 }];

function mockClient(overrides: Partial<MtgApiClient> = {}): MtgApiClient {
  return {
    createGame: vi.fn().mockResolvedValue({ gameId: 'new-game', playerId: 'new-player', playerToken: 'new-secret' }),
    ...overrides,
  } as unknown as MtgApiClient;
}

describe('lobby seat restore and rematch', () => {
  beforeEach(() => {
    useLobbyStore.getState().reset();
    forgetAllPlayerTokens();
    sessionStorage.clear();
  });

  it('takes back a seat this tab holds a token for', () => {
    rememberPlayerToken('game-1', 'player-1', 'secret-1');

    expect(useLobbyStore.getState().restoreSeat('game-1')).toBe(true);
    expect(useLobbyStore.getState().gameId).toBe('game-1');
    expect(useLobbyStore.getState().playerId).toBe('player-1');
  });

  it('has no seat for a game without a token', () => {
    expect(useLobbyStore.getState().restoreSeat('game-1')).toBe(false);
    expect(useLobbyStore.getState().gameId).toBeNull();
  });

  it('does not guess between several seats', () => {
    rememberPlayerToken('game-1', 'player-1', 'secret-1');
    rememberPlayerToken('game-2', 'player-2', 'secret-2');

    expect(useLobbyStore.getState().restoreSeat()).toBe(false);
    expect(useLobbyStore.getState().restoreSeat('game-2')).toBe(true);
    expect(useLobbyStore.getState().gameId).toBe('game-2');
  });

  it('creates a rematch with the previous format, name and deck', async () => {
    const client = mockClient();
    useLobbyStore.setState({
      gameId: 'finished-game',
      playerId: 'player-1',
      playerName: 'Alice',
      lastSetup: {
        format: GameFormat.MODERN,
        gameName: 'Friday Night',
        decklist: DECK,
        sideboard: [],
      },
    });

    await expect(useLobbyStore.getState().rematch(client)).resolves.toBe(true);

    expect(client.createGame).toHaveBeenCalledWith({
      format: GameFormat.MODERN,
      gameName: 'Friday Night (rematch)',
      playerName: 'Alice',
      decklist: DECK,
      sideboard: [],
    });
    expect(useLobbyStore.getState().gameId).toBe('new-game');
    expect(useLobbyStore.getState().lastSetup?.gameName).toBe('Friday Night (rematch)');
  });

  it('does not add the rematch suffix twice', async () => {
    const client = mockClient();
    useLobbyStore.setState({
      playerName: 'Alice',
      lastSetup: {
        format: GameFormat.MODERN,
        gameName: 'Friday Night (rematch)',
        decklist: DECK,
        sideboard: [],
      },
    });

    await useLobbyStore.getState().rematch(client);

    expect(client.createGame).toHaveBeenCalledWith(
      expect.objectContaining({ gameName: 'Friday Night (rematch)' }),
    );
  });

  it('cannot rematch without the earlier game setup', async () => {
    const client = mockClient();

    await expect(useLobbyStore.getState().rematch(client)).resolves.toBe(false);
    expect(client.createGame).not.toHaveBeenCalled();
  });
});
