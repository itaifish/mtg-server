import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { MtgApiClient } from '@/api/client';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameFormat } from '@/types/enums';
import { MAX_GAME_NAME_LENGTH, rematchGameName, yieldToRecordedLobby } from '../rematch';

const FINISHED = '0f3c9a2e-6b1d-4c8e-9a7f-2d5e8b1c4a60';
const REMATCH_NAME = 'Friday Night (rematch 0f3c9a2e)';
const DECK = [{ cardName: 'Mountain', count: 20 }];

type Offer = { gameId: string; playerId: string; rematchGameId?: string };

function client(recorded: string | undefined) {
  return {
    getGameState: vi.fn().mockResolvedValue({ players: [{ playerId: 'p1', name: 'Alice' }] }),
    offerRematch: vi.fn((request: Offer) => Promise.resolve({
      rematchGameId: request.rematchGameId ?? recorded,
    })),
    joinGame: vi.fn().mockResolvedValue({ playerId: 'p4', playerToken: 't' }),
    leaveGame: vi.fn().mockResolvedValue({}),
  } as unknown as MtgApiClient;
}

describe('yieldToRecordedLobby', () => {
  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
    useLobbyStore.getState().reset();
    useLobbyStore.setState({
      gameId: 'ours',
      playerId: 'p1',
      playerName: 'Alice',
      lastSetup: { format: GameFormat.MODERN, gameName: REMATCH_NAME, decklist: DECK, sideboard: [] },
      rematchContext: { gameId: FINISHED, finishedGameId: FINISHED, finishedPlayerId: 'p1', lobbyGameId: 'ours' },
    });
  });

  it('moves to the lobby the opponent offered while this lobby still has one player', async () => {
    const api = client('theirs');

    await expect(yieldToRecordedLobby(api, true)).resolves.toBe('theirs');

    expect(api.leaveGame).toHaveBeenCalledWith({ gameId: 'ours', playerId: 'p1' });
    expect(api.joinGame).toHaveBeenCalledWith({
      gameId: 'theirs', playerName: 'Alice', decklist: DECK, sideboard: [],
    });
    expect(useLobbyStore.getState().rematchContext?.lobbyGameId).toBe('theirs');
  });

  it('stays once both seats are taken', async () => {
    const api = client('theirs');

    await expect(yieldToRecordedLobby(api, false)).resolves.toBeNull();

    expect(api.offerRematch).not.toHaveBeenCalled();
  });

  it('stays when the server still holds this lobby', async () => {
    const api = client('ours');

    await expect(yieldToRecordedLobby(api, true)).resolves.toBeNull();

    expect(api.leaveGame).not.toHaveBeenCalled();
  });

  it('stays when no lobby is recorded', async () => {
    const api = client(undefined);

    await expect(yieldToRecordedLobby(api, true)).resolves.toBeNull();

    expect(api.leaveGame).not.toHaveBeenCalled();
  });

  it('does nothing outside a rematch lobby', async () => {
    useLobbyStore.setState({ rematchContext: null });
    const api = client('theirs');

    await expect(yieldToRecordedLobby(api, true)).resolves.toBeNull();

    expect(api.offerRematch).not.toHaveBeenCalled();
  });

  it('tries again on the next poll after an error', async () => {
    const api = {
      offerRematch: vi.fn().mockRejectedValue(new Error('offline')),
    } as unknown as MtgApiClient;

    await expect(yieldToRecordedLobby(api, true)).resolves.toBeNull();

    expect(useLobbyStore.getState().gameId).toBe('ours');
  });

  it('checks the recorded lobby on every lobby list poll', async () => {
    const api = client('theirs');
    api.listGames = vi.fn().mockResolvedValue({ games: [] });

    await useLobbyStore.getState().fetchGames(api);

    await vi.waitFor(() => expect(useLobbyStore.getState().rematchContext?.lobbyGameId).toBe('theirs'));
  });
});

describe('rematchGameName tag', () => {
  it('replaces the tag of an earlier rematch', () => {
    expect(rematchGameName('Friday Night (rematch 11111111)', FINISHED)).toBe(REMATCH_NAME);
    expect(rematchGameName('Friday Night (rematch)', FINISHED)).toBe(REMATCH_NAME);
  });

  it('shortens a long name to fit the server limit and keeps the tag', () => {
    const name = rematchGameName('x'.repeat(MAX_GAME_NAME_LENGTH), FINISHED);

    expect(name).toHaveLength(MAX_GAME_NAME_LENGTH);
    expect(name.endsWith(' (rematch 0f3c9a2e)')).toBe(true);
  });
});