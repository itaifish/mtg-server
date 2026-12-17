import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { PregamePanel } from '../PregamePanel';
import { ActionBar } from '../ActionBar';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus, LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';

const mockRevealOpeningHand = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    chooseFirstPlayer: vi.fn(),
    keepHand: vi.fn(),
    mulligan: vi.fn(),
    revealOpeningHand: mockRevealOpeningHand,
    passPriority: vi.fn(),
    concede: vi.fn(),
    setAutoPass: vi.fn(),
    isLoading: false,
  }),
}));

vi.mock('@/api/hooks', () => {
  const client = {};
  return { useApiClient: () => client };
});

const LEYLINE = 'Begin the game with Leyline of the Guildpact on the battlefield';
const DEVOURER = 'Reveal Devourer of Destiny from your opening hand';

const OPENING_HAND_ACTIONS: LegalAction[] = [
  { actionType: LegalActionType.REVEAL_OPENING_HAND, objectId: 11, description: LEYLINE },
  { actionType: LegalActionType.REVEAL_OPENING_HAND, objectId: 12, description: DEVOURER },
];

function setState(status: GameStatus, legalActions: LegalAction[]) {
  useGameStore.setState({
    gameState: {
      gameId: 'g1',
      status,
      players: [],
      turnNumber: 1,
      actionCount: 2,
    } as GetGameStateResponse,
    legalActions,
  });
}

describe('opening hand actions', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
    useLobbyStore.setState({ gameId: 'g1', playerId: 'p1' });
  });

  it('shows one button per listed card with the server description', () => {
    setState(GameStatus.IN_PROGRESS, OPENING_HAND_ACTIONS);
    render(<PregamePanel />);

    const panel = screen.getByRole('region', { name: 'Opening hand' });
    expect(panel).toHaveTextContent(LEYLINE);
    expect(panel).toHaveTextContent(DEVOURER);
  });

  it('sends the chosen card', async () => {
    const user = userEvent.setup();
    setState(GameStatus.IN_PROGRESS, OPENING_HAND_ACTIONS);
    render(<PregamePanel />);

    await user.click(screen.getByRole('button', { name: LEYLINE }));
    expect(mockRevealOpeningHand).toHaveBeenCalledWith(11);
    await user.click(screen.getByRole('button', { name: DEVOURER }));
    expect(mockRevealOpeningHand).toHaveBeenCalledWith(12);
  });

  it('does not show a generic action-bar button for an opening hand action', () => {
    render(
      <ActionBar
        legalActions={OPENING_HAND_ACTIONS}
        isMyTurn
        isSubmitting={false}
        onAction={vi.fn()}
        gameStatus={GameStatus.IN_PROGRESS}
      />,
    );

    expect(screen.queryByRole('button', { name: /REVEAL_OPENING_HAND/ })).not.toBeInTheDocument();
  });
});
