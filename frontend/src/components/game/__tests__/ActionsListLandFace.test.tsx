import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, within } from '@testing-library/react';
import { ActionsList } from '../ActionsList';
import { playOptions } from '../playOptions';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { LegalActionType } from '@/types/enums';
import type { CardFace, GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { GAME_ID, IN_GAME, ME } from './gameA11yFixtures';

const SPECIMEN = 12;
const SPECIMEN_NAME = 'Hydroelectric Specimen';
const LABORATORY_NAME = 'Hydroelectric Laboratory';
const SPECIMEN_FACES: CardFace[] = [
  { name: SPECIMEN_NAME, typeLine: 'Creature — Weird', oracleText: 'Flash', manaCost: '{2}{U}', colors: ['BLUE'] },
  { name: LABORATORY_NAME, typeLine: 'Land', oracleText: '{T}: Add {U}.', manaCost: '', colors: [] },
];

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ playLand: vi.fn(), isLoading: false, error: null }),
}));
vi.mock('../useCardOracles', () => ({
  useCardOracles: (names: readonly string[]) => new Map(names.map((name) => [name, { name, typeLine: '', oracleText: '', faces: SPECIMEN_FACES }])),
}));

const STATE: GetGameStateResponse = {
  ...IN_GAME,
  hand: [{ objectId: SPECIMEN, name: SPECIMEN_NAME, oracleId: 'oracle-specimen', cardTypes: ['Creature'], manaCost: ['{2}', '{U}'], manaValue: 3 }],
  battlefield: [],
};

const ACTIONS: LegalAction[] = [
  { actionType: LegalActionType.PASS_PRIORITY },
  { actionType: LegalActionType.PLAY_LAND, objectId: SPECIMEN },
  { actionType: LegalActionType.CAST_SPELL, objectId: SPECIMEN, manaCost: ['{2}', '{U}'] },
];

describe('ActionsList with a modal double-faced land', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
    useGameStore.setState({ gameState: STATE, legalActions: ACTIONS });
  });

  it('names the land face, shows no mana cost and does not ask for mana', () => {
    render(<ActionsList />);
    const play = within(screen.getByRole('group', { name: 'Lands' })).getByRole('button');
    expect(play).toHaveTextContent(`Play ${LABORATORY_NAME}`);
    expect(play).toHaveTextContent(`land side of ${SPECIMEN_NAME}`);
    expect(play).not.toHaveTextContent('needs more mana');
    expect(within(play).queryByRole('img')).not.toBeInTheDocument();
  });

  it('counts the land play as affordable with an empty pool', () => {
    const land = playOptions(STATE, ACTIONS, ME).find((option) => option.kind === LegalActionType.PLAY_LAND);
    expect(land?.affordable).toBe(true);
  });
});
