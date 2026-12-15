import { beforeEach, describe, expect, it, vi } from 'vitest';
import { renderHook, waitFor } from '@testing-library/react';
import { clearCardOracleCache, useCardOracle } from '../useCardOracle';

const api = vi.hoisted(() => ({
  getCard: vi.fn(),
}));

vi.mock('@/api/hooks', () => ({ useApiClient: () => api }));

const CARD = {
  name: 'Lightning Bolt',
  oracleId: 'bolt-oracle',
  typeLine: 'Instant',
  oracleText: 'Lightning Bolt deals 3 damage to any target.',
  manaCost: '{R}',
  colors: ['RED'],
  imageUrl: 'https://example.test/bolt.jpg',
  faces: [
    {
      name: 'Lightning Bolt',
      typeLine: 'Instant',
      oracleText: 'Lightning Bolt deals 3 damage to any target.',
      manaCost: '{R}',
      colors: ['RED'],
    },
  ],
};

describe('useCardOracle', () => {
  beforeEach(() => {
    clearCardOracleCache();
    api.getCard.mockReset();
  });

  it('fetches the card by exact name and maps the API response', async () => {
    api.getCard.mockResolvedValue({ card: CARD });

    const { result } = renderHook(() => useCardOracle('Lightning Bolt'));

    await waitFor(() => expect(result.current.loading).toBe(false));
    expect(api.getCard).toHaveBeenCalledWith('Lightning Bolt');
    expect(result.current.data?.oracleText).toBe(
      'Lightning Bolt deals 3 damage to any target.',
    );
    expect(result.current.data?.faces).toHaveLength(1);
  });

  it('shares one request between callers', async () => {
    api.getCard.mockResolvedValue({ card: CARD });

    const first = renderHook(() => useCardOracle('Lightning Bolt'));
    const second = renderHook(() => useCardOracle('Lightning Bolt'));

    await waitFor(() => expect(first.result.current.loading).toBe(false));
    await waitFor(() => expect(second.result.current.loading).toBe(false));
    expect(api.getCard).toHaveBeenCalledTimes(1);
  });

  it('returns null when the server has no such card', async () => {
    api.getCard.mockRejectedValue(new Error('not found'));

    const { result } = renderHook(() => useCardOracle('Black Lotus'));

    await waitFor(() => expect(result.current.loading).toBe(false));
    expect(result.current.data).toBeNull();
  });

  it('uses the face that matches the requested name', async () => {
    api.getCard.mockResolvedValue({
      card: {
        ...CARD,
        name: 'Ajani, Nacatl Pariah',
        faces: [
          {
            name: 'Ajani, Nacatl Pariah',
            typeLine: 'Legendary Creature — Cat Warrior',
            oracleText: 'When Ajani enters, create a 1/1 white Cat Warrior creature token.',
            manaCost: '{1}{W}',
            colors: ['WHITE'],
          },
          {
            name: 'Ajani, Nacatl Avenger',
            typeLine: 'Legendary Planeswalker — Ajani',
            oracleText: '+1: Put a +1/+1 counter on target creature.',
            manaCost: '',
            colors: ['RED', 'WHITE'],
            loyalty: '3',
          },
        ],
      },
    });

    const { result } = renderHook(() => useCardOracle('Ajani, Nacatl Avenger'));

    await waitFor(() => expect(result.current.loading).toBe(false));
    expect(api.getCard).toHaveBeenCalledWith('Ajani, Nacatl Avenger');
    expect(result.current.data?.typeLine).toBe('Legendary Planeswalker — Ajani');
    expect(result.current.data?.oracleText).toContain('+1: Put a +1/+1 counter');
    expect(result.current.data?.loyalty).toBe('3');
  });

  it('does not call the API without a name', () => {
    const { result } = renderHook(() => useCardOracle(undefined));

    expect(result.current).toEqual({ data: null, loading: false });
    expect(api.getCard).not.toHaveBeenCalled();
  });
});