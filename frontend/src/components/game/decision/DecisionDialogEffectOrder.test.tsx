import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { DecisionDialog } from './DecisionDialog';
import { DAMAGE_EFFECT_ORDER_PROMPT } from './decisionNotes';
import { APPLIES_FIRST, APPLIES_LATER } from './effectOrder';
import { useGameStore } from '@/stores/gameStore';
import { GameStatus } from '@/types/enums';
import type { PendingDecisionInfo } from '@/types/api';
import type { PlayerInfo } from '@/types/models';

const mockAnswerDecision = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ answerDecision: mockAnswerDecision }),
}));
vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => null }));
vi.mock('@/components/game/useCardOracle', () => ({ useCardOracle: () => ({ data: null, loading: false }) }));

const ME = 'p1';
const BONUS_FIRST = 0;
const SHIELD_FIRST = 1;
const BONUS_LABEL = 'Ral, Monsoon Mage: it deals 1 more damage';
const SHIELD_LABEL = 'Deflecting Palm: prevent the damage';

const players: PlayerInfo[] = [
  { playerId: ME, name: 'Alice', lifeTotal: 20, ready: true, handSize: 0, librarySize: 40, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
  { playerId: 'p2', name: 'Bob', lifeTotal: 20, ready: true, handSize: 0, librarySize: 40, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0 },
];

/** CR 616.1: the choice as engine/src/game/replacement/damage.rs asks it of the player the damage would be dealt to. */
const ORDER_CHOICE: PendingDecisionInfo = {
  playerId: ME,
  prompt: DAMAGE_EFFECT_ORDER_PROMPT,
  decision: { chooseMode: { min: 1, max: 1, options: [{ label: BONUS_LABEL }, { label: SHIELD_LABEL }] } },
};

const options = () => within(screen.getByRole('group', { name: 'Options' })).getAllByRole('button');

describe('DecisionDialog with a CR 616.1 order choice for damage', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.setState({
      gameState: { gameId: 'game-1', status: GameStatus.IN_PROGRESS, players, turnNumber: 1, actionCount: 0 },
    });
    render(<DecisionDialog pending={ORDER_CHOICE} playerId={ME} />);
  });

  it('says under the prompt that the chosen effect applies first', () => {
    const dialog = screen.getByRole('dialog', { name: 'Game decision' });

    expect(dialog).toHaveTextContent(DAMAGE_EFFECT_ORDER_PROMPT);
    expect(dialog).toHaveTextContent('More than one effect changes this damage.');
    expect(dialog).toHaveTextContent('The effect you choose applies first.');
  });

  it('names the card of each effect and says what the effect does', () => {
    const [bonus, shield] = options();

    expect(within(bonus).getByText('Ral, Monsoon Mage')).toBeInTheDocument();
    expect(within(bonus).getByText('It deals 1 more damage')).toBeInTheDocument();
    expect(within(shield).getByText('Deflecting Palm')).toBeInTheDocument();
    expect(within(shield).getByText('Prevent the damage')).toBeInTheDocument();
  });

  it('marks no effect before the player chooses', () => {
    expect(screen.queryByText(APPLIES_FIRST)).not.toBeInTheDocument();
    expect(screen.queryByText(APPLIES_LATER)).not.toBeInTheDocument();
  });

  it('marks the chosen effect as the first one and the other as the later one', async () => {
    await userEvent.click(options()[SHIELD_FIRST]);

    const [bonus, shield] = options();
    expect(shield).toHaveAttribute('aria-pressed', 'true');
    expect(within(shield).getByText(APPLIES_FIRST)).toBeInTheDocument();
    expect(within(bonus).getByText(APPLIES_LATER)).toBeInTheDocument();
  });

  it('moves the mark when the player chooses the other effect', async () => {
    await userEvent.click(options()[SHIELD_FIRST]);
    await userEvent.click(options()[BONUS_FIRST]);

    const [bonus, shield] = options();
    expect(within(bonus).getByText(APPLIES_FIRST)).toBeInTheDocument();
    expect(within(shield).getByText(APPLIES_LATER)).toBeInTheDocument();
  });

  it('answers with the index of the effect that applies first', async () => {
    await userEvent.click(options()[SHIELD_FIRST]);
    await userEvent.click(screen.getByRole('button', { name: 'Confirm (1)' }));

    expect(mockAnswerDecision).toHaveBeenCalledWith({ chooseMode: { indices: [SHIELD_FIRST] } });
  });
});
