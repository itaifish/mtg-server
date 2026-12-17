import { beforeEach, describe, expect, it } from 'vitest';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { TableSummary, TABLE_SUMMARY_LABEL } from '../TableSummary';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import type { CounterInfo, GetGameStateResponse } from '@/types/api';
import { BEARS, BEING_ATTACKED, GAME_ID, ME } from './gameA11yFixtures';

const COUNTERS: CounterInfo[] = [
  { counterType: 'PowerToughness(PtModifier { power: 1, toughness: 1 })', count: 2, kind: 'POWER_TOUGHNESS', label: '+1/+1', powerDelta: 1, toughnessDelta: 1 },
  { counterType: 'Named("color:Red")', count: 1, kind: 'CHOSEN_COLOR', label: 'Red', chosenColor: 'RED' },
  { counterType: 'Named("Imprint:42")', count: 1, kind: 'LINKED_CARD', label: 'exiled card' },
];

const WITH_COUNTERS: GetGameStateResponse = {
  ...BEING_ATTACKED,
  battlefield: BEING_ATTACKED.battlefield?.map((permanent) => (permanent.objectId === BEARS ? { ...permanent, counters: COUNTERS } : permanent)),
};

describe('TableSummary counters with the kind the server sends', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
    useGameStore.setState({ gameState: WITH_COUNTERS });
  });

  it('shows the power and toughness counters and the chosen color, and hides the linked card', async () => {
    render(<TableSummary />);
    await userEvent.click(screen.getByRole('button', { name: TABLE_SUMMARY_LABEL }));
    const mine = within(screen.getByRole('region', { name: TABLE_SUMMARY_LABEL })).getByRole('group', { name: 'Your battlefield' });
    const bears = within(mine).getAllByRole('listitem').find((item) => item.textContent?.startsWith('Grizzly Bears'));

    expect(bears?.textContent).toContain('2 +1/+1 counters, Chosen color: Red');
    expect(bears?.textContent).not.toContain('exiled card');
  });
});
