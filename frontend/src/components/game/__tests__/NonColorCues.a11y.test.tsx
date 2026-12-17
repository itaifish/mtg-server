import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { EMPTY_POOL, ManaPoolDisplay } from '../ManaPoolDisplay';
import { MulliganHand } from '../MulliganHand';
import { PhaseIndicator } from '../PhaseIndicator';
import { PlayerClock } from '../clock/ChessClock';
import { AutoPassMode, GamePhase, GameStatus } from '@/types/enums';
import type { CardInfo } from '@/types/api';
import type { ManaPoolInfo } from '@/types/models';

vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));

const POOL: ManaPoolInfo = { ...EMPTY_POOL, blue: { unrestricted: 2 }, red: { unrestricted: 1 } };
const MOUNTAIN: CardInfo = { objectId: 1, name: 'Mountain', oracleId: 'oracle-mountain', cardTypes: ['Land'], manaValue: 0 };
const BOLT: CardInfo = { objectId: 2, name: 'Lightning Bolt', oracleId: 'oracle-bolt', cardTypes: ['Instant'], manaCost: ['{R}'], manaValue: 1 };
const FIVE_MINUTES_MS = 300000;

describe('states shown without color alone (WCAG 1.4.1)', () => {
  it('names the mana pool and letters every pip, with the amount beside it', () => {
    render(<ManaPoolDisplay pool={POOL} />);

    expect(screen.getByRole('img', { name: 'Mana pool: 2 blue, 1 red' })).toBeInTheDocument();
    expect(screen.getByText('U')).toBeInTheDocument();
    expect(screen.getByText('2')).toBeInTheDocument();
    expect(screen.getByText('R')).toBeInTheDocument();
  });

  it('marks a saved stop and the step the game passes to, apart from the ring colors', () => {
    render(
      <PhaseIndicator
        currentStatus={GameStatus.IN_PROGRESS}
        currentPhase={GamePhase.UPKEEP}
        autoPassMode={AutoPassMode.UNTIL_PHASE}
        autoPassStopAtPhase={GamePhase.END_STEP}
        phaseStops={[GamePhase.DRAW]}
      />,
    );

    const savedStop = screen.getByRole('button', { name: 'Draw' });
    expect(savedStop).toHaveAttribute('aria-pressed', 'true');
    expect(savedStop).toHaveTextContent('■ Draw');
    const passTarget = screen.getByRole('button', { name: 'End Step' });
    expect(passTarget).toHaveTextContent('» End Step');
    expect(passTarget).toHaveAttribute('title', expect.stringMatching(/^Passing until End Step\./));
    expect(screen.getByRole('button', { name: 'Upkeep' })).toHaveAttribute('aria-current', 'step');
    expect(screen.getByRole('button', { name: 'Main 1' })).toHaveTextContent(/^Main 1$/);
  });

  it('keeps every phase at full opacity, so the muted text keeps its contrast (WCAG 1.4.3)', () => {
    render(<PhaseIndicator currentStatus={GameStatus.IN_PROGRESS} currentPhase={GamePhase.UPKEEP} />);
    expect(screen.getByRole('button', { name: 'Draw' }).style.opacity).toBe('');
  });

  it('toggles a stop with the S key on a phase, for a player without a mouse (WCAG 2.1.1)', async () => {
    const onTogglePhaseStop = vi.fn();
    const onPassUntilPhase = vi.fn();
    render(
      <PhaseIndicator
        currentStatus={GameStatus.IN_PROGRESS}
        currentPhase={GamePhase.UPKEEP}
        onPassUntilPhase={onPassUntilPhase}
        onTogglePhaseStop={onTogglePhaseStop}
      />,
    );
    const draw = screen.getByRole('button', { name: 'Draw' });
    expect(draw).toHaveAttribute('aria-keyshortcuts', 'S');
    draw.focus();
    await userEvent.keyboard('s');

    expect(onTogglePhaseStop).toHaveBeenCalledWith(GamePhase.DRAW);
    expect(onPassUntilPhase).not.toHaveBeenCalled();
  });

  it('writes "To bottom" on a card picked for the bottom of the library', () => {
    render(<MulliganHand cards={[MOUNTAIN, BOLT]} selectedIds={[BOLT.objectId]} selectable onToggle={vi.fn()} />);

    expect(screen.getByRole('button', { name: 'Lightning Bolt Mana cost: {R} To bottom' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('button', { name: 'Mountain' })).not.toHaveTextContent('To bottom');
  });

  it('marks the running clock with an arrow', () => {
    const { rerender } = render(<PlayerClock name="Alice" remainingMillis={FIVE_MINUTES_MS} running timedOut={false} />);
    expect(screen.getByRole('timer')).toHaveTextContent('▶');

    rerender(<PlayerClock name="Alice" remainingMillis={FIVE_MINUTES_MS} running={false} timedOut={false} />);
    expect(screen.getByRole('timer')).not.toHaveTextContent('▶');
  });
});
