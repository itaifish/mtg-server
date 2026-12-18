import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { TableSummary, TABLE_SUMMARY_LABEL } from '../TableSummary';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import type { GetGameStateResponse, PermanentInfo } from '@/types/api';
import { GAME_ID, IN_GAME, ME } from './gameA11yFixtures';

vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));

const wrenn: PermanentInfo = {
  objectId: 60, name: 'Wrenn and Six', oracleId: 'oracle-wrenn', controller: ME, owner: ME,
  cardTypes: ['Planeswalker'], subtypes: ['Wrenn'], tapped: false, summoningSick: false,
  damageMarked: 0, counters: [{ counterType: 'Loyalty', count: 4, kind: 'LOYALTY', label: 'loyalty' }],
  loyalty: 4, keywords: [],
};

const zones: GetGameStateResponse = {
  ...IN_GAME,
  battlefield: [...(IN_GAME.battlefield ?? []), wrenn],
  exile: [{
    objectId: 61, name: 'Lotus Bloom', oracleId: 'oracle-lotus', cardTypes: ['Artifact'], manaValue: 0,
    counters: [{ counterType: 'Named("time")', count: 3, kind: 'NAMED', label: 'time' }],
  }],
  command: [{ objectId: 62, name: 'Emblem', oracleId: '', cardTypes: [], manaValue: 0 }],
};

async function openSummary() {
  await userEvent.click(screen.getByRole('button', { name: TABLE_SUMMARY_LABEL }));
  return screen.getByRole('region', { name: TABLE_SUMMARY_LABEL });
}

describe('TableSummary zones and counters', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
    useGameStore.setState({ gameState: zones });
  });

  it('lists the time counters on a suspended card in exile', async () => {
    render(<TableSummary />);
    const summary = await openSummary();

    const exile = within(summary).getByRole('group', { name: 'Exile' });
    expect(within(exile).getAllByRole('listitem').map((item) => item.textContent)).toEqual(['Lotus Bloom time x3']);
  });

  it('lists an emblem in the command zone', async () => {
    render(<TableSummary />);
    const summary = await openSummary();

    const command = within(summary).getByRole('group', { name: 'Command zone' });
    expect(within(command).getAllByRole('listitem').map((item) => item.textContent)).toEqual(['Emblem']);
  });

  it('prints a planeswalker loyalty once', async () => {
    render(<TableSummary />);
    const summary = await openSummary();

    const mine = within(summary).getByRole('group', { name: 'Your battlefield' });
    const row = within(mine).getAllByRole('listitem').find((item) => item.textContent?.startsWith('Wrenn and Six'));
    expect(row).toHaveTextContent('Wrenn and Six loyalty 4');
    expect(row?.textContent).not.toContain('loyalty x4');
  });
});
