import { beforeEach, describe, expect, it, vi } from 'vitest';
import { act, render, screen } from '@testing-library/react';
import { PendingDecisionDialog } from './DecisionDialog';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import type { GetGameStateResponse, PendingDecisionInfo, StackEntryInfo } from '@/types/api';
import { GAME_ID, IN_GAME, ME } from '../__tests__/gameA11yFixtures';

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ answerDecision: vi.fn() }),
}));
vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => null }));
vi.mock('@/components/game/useCardOracle', () => ({ useCardOracle: () => ({ data: undefined, loading: false }) }));

const SAGA = "Urza's Saga";
const CONSTRUCT_ABILITY: StackEntryInfo = { name: `${SAGA} ability`, controller: ME, objectId: 61, abilityText: '{2}, {T}: Create a Construct' };
const SEARCH_ABILITY: StackEntryInfo = { name: `${SAGA} ability`, controller: ME, objectId: 62, abilityText: 'Search your library for an artifact card' };
const SEARCH_PROMPT = 'Choose a card';
const TRIGGER_PROMPT = `Choose targets for ${SAGA}: ${SEARCH_ABILITY.abilityText}`;
const FROM = 'From';

function asked(prompt: string): PendingDecisionInfo {
  return { playerId: ME, prompt, decision: { yesNo: {} }, sourceName: SAGA };
}

function state(stack: StackEntryInfo[], pendingDecision?: PendingDecisionInfo): GetGameStateResponse {
  return { ...IN_GAME, stack, pendingDecision };
}

function show(gameState: GetGameStateResponse) {
  act(() => useGameStore.setState({ gameState }));
}

function dialog() {
  return screen.getByRole('dialog', { name: 'Game decision' });
}

describe('DecisionDialog source line', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useLobbyStore.setState({ gameId: GAME_ID, playerId: ME });
  });

  it('tells two abilities of one card apart by the text of the one that asks', () => {
    show(state([CONSTRUCT_ABILITY, SEARCH_ABILITY]));
    render(<PendingDecisionDialog />);

    show(state([CONSTRUCT_ABILITY], asked(SEARCH_PROMPT)));
    expect(dialog()).toHaveTextContent(`${FROM} ${SAGA}: ${SEARCH_ABILITY.abilityText}`);

    show(state([CONSTRUCT_ABILITY]));
    show(state([], asked(SEARCH_PROMPT)));
    expect(dialog()).toHaveTextContent(`${FROM} ${SAGA}: ${CONSTRUCT_ABILITY.abilityText}`);
  });

  it('names the card alone when the client did not see the ability on the stack', () => {
    show(state([]));
    render(<PendingDecisionDialog />);

    show(state([], asked(SEARCH_PROMPT)));

    expect(dialog()).toHaveTextContent(`${FROM} ${SAGA}`);
    expect(dialog()).not.toHaveTextContent(`${SAGA}:`);
  });

  it('shows the name once when the prompt of a trigger target choice names the card', () => {
    show(state([]));
    render(<PendingDecisionDialog />);

    show(state([], asked(TRIGGER_PROMPT)));

    expect(dialog()).toHaveTextContent(TRIGGER_PROMPT);
    expect(dialog()).not.toHaveTextContent(FROM);
    expect(dialog().textContent?.split(SAGA)).toHaveLength(2);
  });
});
