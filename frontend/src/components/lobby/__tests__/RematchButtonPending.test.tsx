import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import type { MtgApiClient } from '@/api/client';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameFormat } from '@/types/enums';
import type { RematchOutcome } from '../rematch';
import { RematchButton } from '../RematchButton';

const FINISHED = 'game-1';
const NEW_LOBBY = 'game-2';

const { startRematch } = vi.hoisted(() => ({ startRematch: vi.fn() }));

vi.mock('../rematch', async () => {
  const actual = await vi.importActual<typeof import('../rematch')>('../rematch');
  return { ...actual, startRematch };
});

const client = {} as MtgApiClient;

/** A promise the test settles by hand, to look at the store while the rematch is open. */
function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((res) => {
    resolve = res;
  });
  return { promise, resolve };
}

async function pressRematch() {
  render(<MemoryRouter><RematchButton client={client} /></MemoryRouter>);
  await userEvent.click(screen.getByRole('button', { name: /rematch/i }));
}

const pendingFor = () => useLobbyStore.getState().rematchPendingFor;

describe('RematchButton and the pending rematch', () => {
  beforeEach(() => {
    sessionStorage.clear();
    startRematch.mockReset();
    useLobbyStore.getState().reset();
    useLobbyStore.setState({
      gameId: FINISHED,
      playerId: 'p2',
      playerName: 'Bob',
      lastSetup: { format: GameFormat.MODERN, gameName: 'Friday Night', decklist: [{ cardName: 'Mountain', count: 60 }], sideboard: [] },
    });
  });

  it('names the finished game before the rematch starts', async () => {
    startRematch.mockImplementation(() => {
      expect(pendingFor()).toBe(FINISHED);
      return new Promise(() => undefined);
    });

    await pressRematch();

    expect(startRematch).toHaveBeenCalledWith(client, FINISHED);
    expect(pendingFor()).toBe(FINISHED);
  });

  it('still names the finished game after the store moved to the new lobby', async () => {
    const outcome = deferred<RematchOutcome>();
    startRematch.mockReturnValue(outcome.promise);
    await pressRematch();

    useLobbyStore.setState({ gameId: NEW_LOBBY });

    expect(pendingFor()).toBe(FINISHED);
  });

  it.each<RematchOutcome>([
    { kind: 'created', gameId: NEW_LOBBY },
    { kind: 'joined', gameId: NEW_LOBBY },
    { kind: 'matchContinues' },
    { kind: 'noDeck' },
    { kind: 'failed', message: 'refused' },
  ])('names no game once the rematch ends as $kind', async (ended) => {
    const outcome = deferred<RematchOutcome>();
    startRematch.mockReturnValue(outcome.promise);
    await pressRematch();

    outcome.resolve(ended);

    await waitFor(() => expect(pendingFor()).toBeNull());
  });
});
