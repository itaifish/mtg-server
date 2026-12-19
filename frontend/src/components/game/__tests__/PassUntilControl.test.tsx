import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { PassUntilControl } from '../PassUntilControl';
import { useGameStore } from '@/stores/gameStore';
import { AutoPassMode, GameStatus } from '@/types/enums';
import type { AutoPassMode as AutoPassModeValue } from '@/types/enums';
import type { GetGameStateResponse, StackEntryInfo } from '@/types/api';
import { axe } from '@/test/axe';

const mockSetAutoPass = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ setAutoPass: mockSetAutoPass, isLoading: false }),
}));

const GRAPESHOT: StackEntryInfo = { name: 'Grapeshot', controller: 'alice', objectId: 4 };

function setGame(stack: StackEntryInfo[], autoPass: AutoPassModeValue = AutoPassMode.NONE) {
  useGameStore.setState({
    gameState: { gameId: 'g1', status: GameStatus.IN_PROGRESS, players: [], turnNumber: 5, actionCount: 9, stack, autoPass } as GetGameStateResponse,
  });
}

describe('PassUntilControl', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
  });

  it('passes until the stack is empty', async () => {
    const user = userEvent.setup();
    setGame([GRAPESHOT]);
    render(<PassUntilControl canPass />);

    const toggle = screen.getByRole('button', { name: 'Pass Until…' });
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    await user.click(toggle);
    expect(toggle).toHaveAttribute('aria-expanded', 'true');
    await user.click(screen.getByRole('button', { name: 'Stack is empty' }));

    expect(mockSetAutoPass).toHaveBeenCalledWith(AutoPassMode.UNTIL_STACK_EMPTY);
    expect(screen.queryByRole('group', { name: 'Pass priority until' })).not.toBeInTheDocument();
  });

  it('offers the turn stops and not the stack stop when the stack is empty', async () => {
    const user = userEvent.setup();
    setGame([]);
    render(<PassUntilControl canPass />);

    await user.click(screen.getByRole('button', { name: 'Pass Until…' }));
    expect(screen.getByRole('button', { name: 'Stack is empty' })).toBeDisabled();
    await user.click(screen.getByRole('button', { name: 'My next turn' }));

    expect(mockSetAutoPass).toHaveBeenCalledWith(AutoPassMode.UNTIL_MY_NEXT_TURN);
  });

  it('closes with Escape and returns focus to its button', async () => {
    const user = userEvent.setup();
    setGame([GRAPESHOT]);
    render(<PassUntilControl canPass />);

    await user.click(screen.getByRole('button', { name: 'Pass Until…' }));
    expect(screen.getByRole('group', { name: 'Pass priority until' })).toHaveAccessibleDescription(/Stops early when you have a choice to make/);
    await user.keyboard('{Escape}');

    expect(screen.queryByRole('group', { name: 'Pass priority until' })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Pass Until…' })).toHaveFocus();
  });

  it('says until when the server passes, and stops on request', async () => {
    const user = userEvent.setup();
    setGame([GRAPESHOT], AutoPassMode.UNTIL_END_OF_TURN);
    render(<PassUntilControl canPass={false} />);

    expect(screen.getByRole('status')).toHaveTextContent('Passing until the end of the turn');
    await user.click(screen.getByRole('button', { name: 'Stop Passing' }));

    expect(mockSetAutoPass).toHaveBeenCalledWith(AutoPassMode.NONE);
  });

  it('shows nothing without priority while the server does not pass', () => {
    setGame([GRAPESHOT]);
    const { container } = render(<PassUntilControl canPass={false} />);
    expect(container).toBeEmptyDOMElement();
  });

  it('has no accessibility violations when open', async () => {
    const user = userEvent.setup();
    setGame([GRAPESHOT]);
    const { container } = render(<PassUntilControl canPass />);
    await user.click(screen.getByRole('button', { name: 'Pass Until…' }));
    expect(await axe(container)).toHaveNoViolations();
  });
});
