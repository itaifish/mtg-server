import { fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { GamePhase, GameStatus, LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { TurnGuide } from '../TurnGuide';

const mockPlayLand = vi.fn();
vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ playLand: mockPlayLand }),
}));

const MOUNTAIN_ID = 11;
const BOLT_ID = 12;
const STRAND_ID = 13;
const SHOCK_ID = 14;
const FETCH_ABILITY_INDEX = 0;

const STATE = {
  gameId: 'g1',
  status: GameStatus.IN_PROGRESS,
  players: [{ playerId: 'alice', name: 'Alice' }, { playerId: 'bob', name: 'Bob' }],
  activePlayerId: 'alice',
  priorityPlayerId: 'alice',
  phase: GamePhase.PRECOMBAT_MAIN,
  turnNumber: 1,
  actionCount: 3,
  hand: [
    { objectId: MOUNTAIN_ID, name: 'Mountain', cardTypes: ['Land'] },
    { objectId: BOLT_ID, name: 'Lightning Bolt', cardTypes: ['Instant'], manaCost: ['{R}'], manaValue: 1 },
  ],
  battlefield: [{ objectId: STRAND_ID, name: 'Flooded Strand', cardTypes: ['Land'], controller: 'alice' }],
} as unknown as GetGameStateResponse;

const ACTIONS = [
  { actionType: LegalActionType.PASS_PRIORITY },
  { actionType: LegalActionType.PLAY_LAND, objectId: MOUNTAIN_ID },
  { actionType: LegalActionType.CAST_SPELL, objectId: BOLT_ID, manaCost: ['{R}'] },
  { actionType: LegalActionType.ACTIVATE_ABILITY, objectId: STRAND_ID, abilityIndex: FETCH_ABILITY_INDEX, description: 'Search for a land' },
] as LegalAction[];

describe('TurnGuide', () => {
  beforeEach(() => {
    mockPlayLand.mockClear();
    useUiStore.getState().reset();
    useLobbyStore.setState({ playerId: 'alice', gameId: 'g1' });
    useGameStore.setState({ gameState: STATE, legalActions: ACTIONS, isSubmitting: false });
  });

  it('says what the player can do', () => {
    render(<TurnGuide />);
    expect(screen.getByRole('status')).toHaveTextContent(
      'Your turn: main phase. You can play a land, cast spells or activate abilities. Pass when you are done.',
    );
  });

  it('plays a land from its button', async () => {
    render(<TurnGuide />);
    await userEvent.click(screen.getByRole('button', { name: /Play Mountain/ }));
    expect(mockPlayLand).toHaveBeenCalledWith(MOUNTAIN_ID);
  });

  it('starts casting a spell with its cost', async () => {
    render(<TurnGuide />);
    await userEvent.click(screen.getByRole('button', { name: /Cast Lightning Bolt/ }));
    expect(useUiStore.getState().pendingCast).toMatchObject({ objectId: BOLT_ID, cardName: 'Lightning Bolt', manaCost: ['{R}'] });
  });

  it('starts an ability with its index and description', async () => {
    render(<TurnGuide />);
    await userEvent.click(screen.getByRole('button', { name: /Use Flooded Strand: Search for a land/ }));
    expect(useUiStore.getState().pendingCast).toMatchObject({
      objectId: STRAND_ID,
      abilityIndex: FETCH_ABILITY_INDEX,
      abilityDescription: 'Search for a land',
    });
  });

  it('picks an option with its number key', () => {
    render(<TurnGuide />);
    fireEvent.keyDown(window, { key: '1' });
    expect(mockPlayLand).toHaveBeenCalledWith(MOUNTAIN_ID);
  });

  it('disables the options while a cast is being paid', () => {
    useUiStore.setState({ pendingCast: { objectId: BOLT_ID, cardName: 'Lightning Bolt', manaValue: 1 } });
    render(<TurnGuide />);
    expect(screen.getByRole('button', { name: /Play Mountain/ })).toBeDisabled();
  });
});

describe('TurnGuide mana check', () => {
  beforeEach(() => {
    useLobbyStore.setState({ playerId: 'alice', gameId: 'g1' });
    useUiStore.getState().reset();
  });

  it('marks a spell the player has no mana for and lists it after the spells they can cast', () => {
    const shock = { objectId: SHOCK_ID, name: 'Shock', cardTypes: ['Instant'], manaCost: [], manaValue: 0 };
    useGameStore.setState({
      gameState: { ...STATE, hand: [...(STATE.hand ?? []), shock] } as GetGameStateResponse,
      legalActions: [...ACTIONS, { actionType: LegalActionType.CAST_SPELL, objectId: SHOCK_ID, manaCost: [] } as LegalAction],
      isSubmitting: false,
    });
    render(<TurnGuide />);
    const spells = within(screen.getByRole('group', { name: 'Spells' })).getAllByRole('button');
    const bolt = screen.getByRole('button', { name: /Cast Lightning Bolt/ });
    expect(bolt).toHaveTextContent('(needs more mana)');
    expect(bolt).toBeEnabled();
    expect(spells.map((spell) => spell.textContent)).toEqual([
      'Cast Shock',
      'Cast Lightning BoltR(needs more mana)',
    ]);
  });

  it('does not mark a spell the untapped lands can pay for', () => {
    const redSource = { actionType: LegalActionType.ACTIVATE_MANA_ABILITY, objectId: STRAND_ID, manaProduced: { white: { unrestricted: 0 }, blue: { unrestricted: 0 }, black: { unrestricted: 0 }, red: { unrestricted: 1 }, green: { unrestricted: 0 }, colorless: { unrestricted: 0 } } } as unknown as LegalAction;
    useGameStore.setState({ gameState: STATE, legalActions: [...ACTIONS, redSource], isSubmitting: false });
    render(<TurnGuide />);
    expect(screen.getByRole('button', { name: /Cast Lightning Bolt/ })).not.toHaveTextContent('(needs more mana)');
  });
});

describe('TurnGuide copies', () => {
  it('shows one button for two copies of a land', () => {
    const secondMountain = { objectId: 99, name: 'Mountain', cardTypes: ['Land'] };
    useLobbyStore.setState({ playerId: 'alice', gameId: 'g1' });
    useGameStore.setState({
      gameState: { ...STATE, hand: [...(STATE.hand ?? []), secondMountain] } as GetGameStateResponse,
      legalActions: [...ACTIONS, { actionType: LegalActionType.PLAY_LAND, objectId: 99 } as LegalAction],
      isSubmitting: false,
    });
    render(<TurnGuide />);
    expect(screen.getAllByRole('button', { name: /Play Mountain/ })).toHaveLength(1);
    expect(screen.getByRole('button', { name: /Play Mountain/ })).toHaveTextContent('Play Mountain (x2)');
  });
});
