import { beforeEach, describe, expect, it, vi } from 'vitest';
import { act, renderHook, waitFor } from '@testing-library/react';
import type { ReactNode } from 'react';
import { ApiClientContext } from '@/api/apiClientContext';
import type { MtgApiClient } from '@/api/client';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus, LegalActionType } from '@/types/enums';
import { ManaRestriction } from '@/types/models';
import type { LegalAction, ManaPoolInfo } from '@/types/models';
import { clearCardOracleCache } from '../cardOracleCache';
import { usePlayPurposes } from '../usePlayPurposes';

const PLAYER = 'p1';
const KAITO = 'Kaito, Bane of Nightmares';

const POOL: ManaPoolInfo = {
  white: { unrestricted: 0 },
  blue: { unrestricted: 0 },
  black: { unrestricted: 0 },
  red: { unrestricted: 0 },
  green: { unrestricted: 0, restricted: [{ amount: 1, restriction: ManaRestriction.LEGENDARY_SPELL }] },
  colorless: { unrestricted: 0 },
};

const CAST_KAITO: LegalAction = {
  actionType: LegalActionType.CAST_SPELL,
  objectId: 1,
  manaCost: ['{G}'],
};

const client = {
  getCard: vi.fn(async (name: string) => ({
    card: {
      oracleId: 'kaito',
      name,
      typeLine: 'Legendary Planeswalker — Kaito',
      oracleText: '',
      manaCost: '{2}{U}',
      colors: [],
      imageUrl: '',
      faces: [],
    },
  })),
} as unknown as MtgApiClient;

function wrapper({ children }: { children: ReactNode }) {
  return <ApiClientContext.Provider value={client}>{children}</ApiClientContext.Provider>;
}

describe('usePlayPurposes', () => {
  beforeEach(() => {
    clearCardOracleCache();
    vi.mocked(client.getCard).mockClear();
    useGameStore.getState().reset();
    useLobbyStore.setState({ playerId: PLAYER });
    useGameStore.setState({
      gameState: {
        gameId: 'g1',
        status: GameStatus.IN_PROGRESS,
        players: [
          { playerId: PLAYER, name: 'Alice', lifeTotal: 20, ready: true, handSize: 1, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0, manaPool: POOL },
        ],
        turnNumber: 1,
        actionCount: 0,
        hand: [{ objectId: 1, name: KAITO, oracleId: 'kaito', cardTypes: ['Planeswalker'], manaCost: ['{G}'], manaValue: 1 }],
      },
      legalActions: [CAST_KAITO],
    });
  });

  it('loads the card text and reports the legendary spell it pays for', async () => {
    const { result } = renderHook(() => usePlayPurposes(), { wrapper });

    expect(result.current.ready).toBe(false);
    await waitFor(() => expect(result.current.ready).toBe(true));

    expect(client.getCard).toHaveBeenCalledWith(KAITO);
    expect(result.current.purposeOf(CAST_KAITO).isLegendarySpell).toBe(true);
  });

  it('does not fetch card text when the player has no restricted mana', async () => {
    useGameStore.setState({
      gameState: {
        ...useGameStore.getState().gameState!,
        players: [{
          ...useGameStore.getState().gameState!.players[0],
          manaPool: { ...POOL, green: { unrestricted: 1 } },
        }],
      },
    });

    const { result } = renderHook(() => usePlayPurposes(), { wrapper });

    expect(result.current.ready).toBe(true);
    await act(async () => { await Promise.resolve(); });
    expect(client.getCard).not.toHaveBeenCalled();
  });
});
