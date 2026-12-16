import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import type { MtgApiClient } from '@/api/client';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameFormat } from '@/types/enums';
import { RematchButton } from '../RematchButton';

const FINISHED = 'game-1';
const OTHER_GAME = 'game-2';
const FAILURE = 'the server is down';
const FAILED_TEXT = `Rematch failed: ${FAILURE}`;

function failingClient(): MtgApiClient {
  return {
    getMatch: vi.fn().mockRejectedValue(new Error('no match')),
    offerRematch: vi.fn().mockRejectedValue(new Error(FAILURE)),
    leaveGame: vi.fn().mockResolvedValue({}),
  } as unknown as MtgApiClient;
}

function renderButton(client: MtgApiClient) {
  return render(<MemoryRouter><RematchButton client={client} /></MemoryRouter>);
}

describe('RematchButton notice', () => {
  beforeEach(() => {
    sessionStorage.clear();
    useLobbyStore.getState().reset();
    useLobbyStore.setState({
      gameId: FINISHED,
      playerId: 'p2',
      playerName: 'Bob',
      lastSetup: { format: GameFormat.MODERN, gameName: 'Friday Night', decklist: [{ cardName: 'Mountain', count: 60 }], sideboard: [] },
    });
  });

  it('keeps the failure for the button that replaces the one pressed', async () => {
    const user = userEvent.setup();
    const client = failingClient();
    const first = renderButton(client);
    await user.click(screen.getByRole('button', { name: /rematch/i }));
    expect(await screen.findByText(FAILED_TEXT)).toBeInTheDocument();

    first.unmount();
    renderButton(client);

    expect(screen.getByText(FAILED_TEXT)).toBeInTheDocument();
    expect(useLobbyStore.getState().rematchNotice).toEqual({ gameId: FINISHED, text: FAILED_TEXT });
  });

  it('clears the failure when the player tries again', async () => {
    const user = userEvent.setup();
    useLobbyStore.getState().setRematchNotice({ gameId: FINISHED, text: FAILED_TEXT });
    const client = {
      getMatch: vi.fn(() => new Promise(() => undefined)),
    } as unknown as MtgApiClient;
    renderButton(client);
    expect(screen.getByText(FAILED_TEXT)).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: /rematch/i }));

    expect(screen.queryByText(FAILED_TEXT)).not.toBeInTheDocument();
    expect(useLobbyStore.getState().rematchNotice).toBeNull();
  });

  it('does not show the failure of one game on the result screen of another', () => {
    useLobbyStore.getState().setRematchNotice({ gameId: FINISHED, text: FAILED_TEXT });
    useLobbyStore.setState({ gameId: OTHER_GAME });

    renderButton(failingClient());

    expect(screen.queryByText(FAILED_TEXT)).not.toBeInTheDocument();
  });

  it('forgets the failure when the lobby store is reset', () => {
    useLobbyStore.getState().setRematchNotice({ gameId: FINISHED, text: FAILED_TEXT });

    useLobbyStore.getState().reset();

    expect(useLobbyStore.getState().rematchNotice).toBeNull();
  });
});
