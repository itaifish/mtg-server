import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ActionsList } from '../ActionsList';
import { CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import { LegalActionType } from '@/types/enums';
import type { GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { GAME_ID, IN_GAME, ME } from './gameA11yFixtures';
import {
  colorlessPool, CONSTRUCT_INDEX, MAKE_CONSTRUCT, PASS, SAGA, tapForColorless, WASTES_A, WASTES_B,
} from './urzasSagaFixtures';

const activateAbility = vi.fn();
const activateManaAbility = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    playLand: vi.fn(),
    castSpell: vi.fn(),
    activateAbility,
    activateManaAbility,
    isLoading: false,
    error: null,
  }),
}));
vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));

const AUTO_TAP_BLOCKED = /Auto-tap cannot cover this cost/;

function withPool(state: GetGameStateResponse, colorless: number): GetGameStateResponse {
  return {
    ...state,
    players: state.players.map((player) => (player.playerId === ME ? { ...player, manaPool: colorlessPool(colorless) } : player)),
  };
}

const SAGA_IN_PLAY: GetGameStateResponse = withPool({
  ...IN_GAME,
  stack: [],
  hand: [],
  battlefield: [
    {
      objectId: SAGA, name: "Urza's Saga", oracleId: 'oracle-saga', controller: ME, owner: ME, cardTypes: ['Enchantment', 'Land'],
      subtypes: ['Saga'], tapped: false, summoningSick: false, damageMarked: 0, counters: [], keywords: [],
    },
  ],
}, 0);

/** Taps the permanent as the server does: one colorless mana more, and its mana abilities are gone. */
function tapOnServer(objectId: number): Promise<void> {
  const { gameState, legalActions } = useGameStore.getState();
  const colorless = gameState!.players.find((player) => player.playerId === ME)!.manaPool!.colorless.unrestricted;
  useGameStore.setState({
    gameState: { ...withPool(gameState!, colorless + 1), actionCount: gameState!.actionCount + 1 },
    legalActions: legalActions.filter((action) =>
      action.actionType !== LegalActionType.ACTIVATE_MANA_ABILITY || action.objectId !== objectId),
  });
  return Promise.resolve();
}

function start(actions: LegalAction[]) {
  useGameStore.setState({ gameState: SAGA_IN_PLAY, legalActions: actions });
  render(<><CastingOverlay /><ActionsList /></>);
  return userEvent.click(screen.getByRole('button', { name: /Urza's Saga/ }));
}

describe('CastingOverlay auto-tap for an ability that taps its source', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    activateManaAbility.mockImplementation(tapOnServer);
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useUiStore.setState({ autoPassWhenIdle: false, autoTapLands: true });
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
  });

  it("taps the two other lands and leaves Urza's Saga untapped for its {T} cost", async () => {
    await start([PASS, tapForColorless(SAGA), tapForColorless(WASTES_A), tapForColorless(WASTES_B), MAKE_CONSTRUCT]);

    await waitFor(() => expect(activateAbility).toHaveBeenCalledTimes(1));
    expect(activateManaAbility.mock.calls.map(([objectId]) => objectId).sort()).toEqual([WASTES_A, WASTES_B]);
    expect(activateAbility.mock.calls[0].slice(0, 2)).toEqual([SAGA, CONSTRUCT_INDEX]);
  });

  it("does not tap Urza's Saga when it and one land are all the mana", async () => {
    await start([PASS, tapForColorless(SAGA), tapForColorless(WASTES_A), MAKE_CONSTRUCT]);

    expect(await screen.findByText(AUTO_TAP_BLOCKED)).toBeInTheDocument();
    expect(activateManaAbility).not.toHaveBeenCalled();
    expect(activateAbility).not.toHaveBeenCalled();
  });
});
