import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { CastingOverlay } from '../CastingOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus, LegalActionType, ManaType } from '@/types/enums';
import { ManaRestriction } from '@/types/models';
import type { CardInfo, GetGameStateResponse } from '@/types/api';
import type { LegalAction, ManaPoolInfo } from '@/types/models';
import type { CardOracle } from '../useCardOracle';

const mockActivateManaAbility = vi.fn();
const mockCastSpell = vi.fn();

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({
    activateManaAbility: mockActivateManaAbility,
    castSpell: mockCastSpell,
    isLoading: false,
    error: null,
  }),
}));

const THOUGHT_KNOT_ORACLE_ID = 'tks';
const ORACLES: Record<string, CardOracle> = {
  [THOUGHT_KNOT_ORACLE_ID]: {
    name: 'Thought-Knot Seer',
    typeLine: 'Creature \u2014 Eldrazi',
    oracleText: 'When this creature enters, target opponent reveals their hand.',
  },
};

vi.mock('../useCardOracle', () => ({
  useCardOracle: (oracleId?: string) => ({ data: oracleId ? ORACLES[oracleId] ?? null : null, loading: false }),
}));

type PoolAmounts = Partial<Record<keyof ManaPoolInfo, number>>;

function pool(amounts: PoolAmounts = {}): ManaPoolInfo {
  const slot = (key: keyof ManaPoolInfo) => ({ unrestricted: amounts[key] ?? 0 });
  return {
    white: slot('white'),
    blue: slot('blue'),
    black: slot('black'),
    red: slot('red'),
    green: slot('green'),
    colorless: slot('colorless'),
  };
}

const CHALICE_ID = 1;
const DISMEMBER_ID = 2;
const SEER_ID = 3;
const HAND: CardInfo[] = [
  { objectId: CHALICE_ID, name: 'Chalice of the Void', oracleId: 'chalice', cardTypes: ['Artifact'], manaCost: ['{X}', '{X}'], manaValue: 0 },
  { objectId: DISMEMBER_ID, name: 'Dismember', oracleId: 'dismember', cardTypes: ['Instant'], manaCost: ['{1}', '{B/P}', '{B/P}'], manaValue: 3 },
  { objectId: SEER_ID, name: 'Thought-Knot Seer', oracleId: THOUGHT_KNOT_ORACLE_ID, cardTypes: ['Creature'], manaCost: ['{3}', '{C}'], manaValue: 4 },
];

function setState(manaPool: ManaPoolInfo, lifeTotal = 20) {
  const state: GetGameStateResponse = {
    gameId: 'g1',
    status: GameStatus.IN_PROGRESS,
    players: [
      { playerId: 'p1', name: 'Alice', lifeTotal, ready: true, handSize: HAND.length, librarySize: 50, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0, manaPool },
    ],
    turnNumber: 1,
    actionCount: 0,
    priorityPlayerId: 'p1',
    activePlayerId: 'p1',
    hand: HAND,
  };
  useGameStore.setState({ gameState: state });
}

function startCasting(objectId: number) {
  const card = HAND.find((candidate) => candidate.objectId === objectId)!;
  useUiStore.setState({
    pendingCast: { objectId, cardName: card.name, manaValue: card.manaValue, manaCost: card.manaCost },
  });
}

function wastes(objectId: number): LegalAction {
  return {
    actionType: LegalActionType.ACTIVATE_MANA_ABILITY,
    objectId,
    abilityIndex: 0,
    manaProduced: pool({ colorless: 1 }),
  };
}

const COLORLESS_THREE = [ManaType.COLORLESS, ManaType.COLORLESS, ManaType.COLORLESS];

describe('CastingOverlay choices', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ playerId: 'p1', gameId: 'g1' });
    useGameStore.setState({ legalActions: [] });
  });

  it('asks for X before casting and sends X mana on each {X}', async () => {
    setState(pool({ colorless: 6 }));
    startCasting(CHALICE_ID);
    render(<CastingOverlay />);

    expect(screen.getByLabelText('X value').textContent).toBe('0');
    for (let step = 0; step < 3; step++) fireEvent.click(screen.getByLabelText('Increase X'));
    expect(screen.getByLabelText('X value').textContent).toBe('3');
    expect(screen.getByLabelText('Increase X')).toBeDisabled();
    expect(mockCastSpell).not.toHaveBeenCalled();

    fireEvent.click(screen.getByText('Continue'));
    fireEvent.click(screen.getByText('Cast'));

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalled());
    expect(mockCastSpell).toHaveBeenCalledWith(
      CHALICE_ID,
      [{ paidWith: COLORLESS_THREE }, { paidWith: COLORLESS_THREE }],
      undefined,
      3,
    );
  });

  it('bounds X by the mana that untapped sources can still add', () => {
    setState(pool());
    useGameStore.setState({ legalActions: [wastes(10), wastes(11), wastes(12), wastes(13)] });
    startCasting(CHALICE_ID);
    render(<CastingOverlay />);

    fireEvent.click(screen.getByLabelText('Increase X'));
    fireEvent.click(screen.getByLabelText('Increase X'));

    expect(screen.getByLabelText('X value').textContent).toBe('2');
    expect(screen.getByLabelText('Increase X')).toBeDisabled();
  });

  it('does not auto-tap until X is announced', () => {
    setState(pool());
    useGameStore.setState({ legalActions: [wastes(10), wastes(11)] });
    useUiStore.setState({ autoTapLands: true });
    startCasting(CHALICE_ID);
    render(<CastingOverlay />);

    expect(screen.getByRole('dialog', { name: 'Choices for Chalice of the Void' })).toBeInTheDocument();
    expect(mockActivateManaAbility).not.toHaveBeenCalled();
  });

  it('pays Phyrexian symbols with life and shows the life cost', async () => {
    setState(pool({ red: 1 }));
    startCasting(DISMEMBER_ID);
    render(<CastingOverlay />);

    const label = 'Phyrexian symbols paid with life (of 2)';
    fireEvent.click(screen.getByLabelText(`Increase ${label}`));
    fireEvent.click(screen.getByLabelText(`Increase ${label}`));
    expect(screen.getByText('Life cost: 4')).toBeInTheDocument();

    fireEvent.click(screen.getByText('Continue'));
    const cast = screen.getByText('Cast');
    expect(cast).not.toBeDisabled();
    fireEvent.click(cast);

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalled());
    expect(mockCastSpell).toHaveBeenCalledWith(
      DISMEMBER_ID,
      [{ paidWith: [ManaType.RED] }, { paidWith: [] }, { paidWith: [] }],
      undefined,
      undefined,
    );
  });

  it('offers no more life payments than the life total covers', () => {
    setState(pool({ red: 1 }), 3);
    startCasting(DISMEMBER_ID);
    render(<CastingOverlay />);

    const label = 'Phyrexian symbols paid with life (of 2)';
    fireEvent.click(screen.getByLabelText(`Increase ${label}`));

    expect(screen.getByLabelText(`Increase ${label}`)).toBeDisabled();
  });

  it('casts an Eldrazi spell with Eldrazi Temple mana alone', async () => {
    setState({
      ...pool(),
      colorless: {
        unrestricted: 0,
        restricted: [{ amount: 4, restriction: ManaRestriction.ELDRAZI_SPELL_OR_ABILITY }],
      },
    });
    startCasting(SEER_ID);
    render(<CastingOverlay />);

    const cast = screen.getByText('Cast');
    expect(cast).not.toBeDisabled();
    fireEvent.click(cast);

    await waitFor(() => expect(mockCastSpell).toHaveBeenCalled());
    expect(mockCastSpell).toHaveBeenCalledWith(
      SEER_ID,
      [{ paidWith: COLORLESS_THREE }, { paidWith: [ManaType.COLORLESS] }],
      undefined,
      undefined,
    );
  });

  it('does not let Eldrazi Temple mana cast a spell that is not Eldrazi', () => {
    setState({
      ...pool(),
      colorless: {
        unrestricted: 0,
        restricted: [{ amount: 4, restriction: ManaRestriction.ELDRAZI_SPELL_OR_ABILITY }],
      },
    });
    startCasting(CHALICE_ID);
    render(<CastingOverlay />);

    fireEvent.click(screen.getByLabelText('Increase X'));

    expect(screen.getByLabelText('X value').textContent).toBe('0');
  });
});
