import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { CardPreview, CARD_PREVIEW_LABEL, CLOSE_PREVIEW_LABEL } from '../CardPreview';
import { TableSummary, TABLE_SUMMARY_LABEL } from '../TableSummary';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import type { GetGameStateResponse } from '@/types/api';
import { axe } from '@/test/axe';
import { BEARS, BEING_ATTACKED, GAME_ID, GOBLIN, IN_GAME, ME } from './gameA11yFixtures';

vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({
  useCardOracle: () => ({ data: { name: 'Grizzly Bears', typeLine: 'Creature - Bear', oracleText: 'A bear of little text.' }, loading: false }),
}));

const BLOCKING: GetGameStateResponse = {
  ...BEING_ATTACKED,
  battlefield: BEING_ATTACKED.battlefield?.map((permanent) => {
    if (permanent.objectId === BEARS) return { ...permanent, damageMarked: 1, counters: [{ counterType: 'PowerToughness', count: 1 }] };
    return permanent.cardTypes.includes('Land') ? { ...permanent, power: undefined, toughness: undefined } : permanent;
  }),
  combat: { attackers: BEING_ATTACKED.combat?.attackers ?? [], blockers: [{ objectId: BEARS, blockingId: GOBLIN }] },
};

async function openSummary() {
  await userEvent.click(screen.getByRole('button', { name: TABLE_SUMMARY_LABEL }));
  return screen.getByRole('region', { name: TABLE_SUMMARY_LABEL });
}

describe('TableSummary (WCAG 1.1.1)', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
    useGameStore.setState({ gameState: BLOCKING });
  });

  it('is closed until the player opens it', async () => {
    render(<TableSummary />);
    const toggle = screen.getByRole('button', { name: TABLE_SUMMARY_LABEL });
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    expect(screen.queryByRole('region', { name: TABLE_SUMMARY_LABEL })).not.toBeInTheDocument();

    await openSummary();
    expect(toggle).toHaveAttribute('aria-expanded', 'true');
  });

  it('lists the hand and each battlefield with the states the table shows by position and glow', async () => {
    render(<TableSummary />);
    const summary = await openSummary();

    const hand = within(summary).getByRole('group', { name: 'Your hand' });
    expect(within(hand).getAllByRole('listitem').map((item) => item.textContent)).toEqual(['Mountain', 'Lightning Bolt {R}']);

    const mine = within(summary).getByRole('group', { name: 'Your battlefield' });
    expect(within(mine).getAllByRole('listitem').map((item) => item.textContent)).toEqual([
      'Forest tapped',
      'Grizzly Bears 2/2, blocking Goblin Guide, 1 damage, 1 +1/+1 counter',
      'Flooded Strand',
    ]);

    const theirs = within(summary).getByRole('group', { name: "Bob's battlefield" });
    expect(within(theirs).getAllByRole('listitem').map((item) => item.textContent)).toEqual(['Goblin Guide 2/2, attacking']);
  });

  it('names both battlefields by player for a viewer with no seat', async () => {
    useLobbyStore.setState({ playerId: null });
    render(<TableSummary />);
    const summary = await openSummary();

    expect(within(summary).getByRole('group', { name: "Alice's battlefield" })).toBeInTheDocument();
    expect(within(summary).getByRole('group', { name: "Bob's battlefield" })).toBeInTheDocument();
    expect(within(summary).queryByRole('group', { name: 'Your hand' })).not.toBeInTheDocument();
  });

  it('opens the card preview from the keyboard, and the preview reads the rules text in a live region', async () => {
    const user = userEvent.setup();
    render(<><TableSummary /><CardPreview /></>);
    const summary = await openSummary();

    within(summary).getByRole('button', { name: 'Show Grizzly Bears' }).focus();
    await user.keyboard('{Enter}');

    const preview = screen.getByRole('region', { name: CARD_PREVIEW_LABEL });
    expect(preview).toHaveTextContent('A bear of little text.');
    expect(preview.parentElement).toHaveAttribute('aria-live', 'polite');

    within(preview).getByRole('button', { name: CLOSE_PREVIEW_LABEL }).focus();
    await user.keyboard('{Enter}');
    expect(screen.queryByRole('region', { name: CARD_PREVIEW_LABEL })).not.toBeInTheDocument();
  });

  it('has no serious or critical violations when open with a card shown', async () => {
    useGameStore.setState({ gameState: IN_GAME });
    const { baseElement } = render(<main><TableSummary /><CardPreview /></main>);
    const summary = await openSummary();
    await userEvent.click(within(summary).getByRole('button', { name: 'Show Grizzly Bears' }));

    expect(screen.getByRole('region', { name: CARD_PREVIEW_LABEL })).toBeInTheDocument();
    expect(await axe(baseElement)).toHaveNoViolations();
  });
});
