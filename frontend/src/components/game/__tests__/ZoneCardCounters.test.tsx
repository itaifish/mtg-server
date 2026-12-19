import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { CardPreview } from '../CardPreview';
import { ZoneOverlay } from '../ZoneOverlay';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus } from '@/types/enums';
import type { CardInfo, GetGameStateResponse } from '@/types/api';

vi.mock('@/hooks/useCardImage', () => ({
  useCardImage: () => undefined,
}));

vi.mock('@/hooks/useGameActions', () => ({
  useGameActions: () => ({ playLand: vi.fn() }),
}));

vi.mock('../useCardOracle', () => ({
  useCardOracle: () => ({ data: null, loading: false }),
}));

const TIME_LABEL = 'time x3';
const BLOOM: CardInfo = {
  objectId: 7,
  name: 'Lotus Bloom',
  oracleId: 'bloom',
  cardTypes: ['Artifact'],
  manaValue: 0,
  counters: [{ counterType: 'Named("time")', count: 3, kind: 'NAMED', label: 'time' }],
};

function setState(zone: Partial<GetGameStateResponse>) {
  useGameStore.setState({
    gameState: { gameId: 'g1', status: GameStatus.IN_PROGRESS, players: [], turnNumber: 1, actionCount: 0, ...zone },
  });
}

describe('counters on cards outside the battlefield', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ playerId: 'p1', gameId: 'g1' });
  });

  it('shows the time counters of a suspended card in the card preview', () => {
    setState({ exile: [BLOOM] });
    useUiStore.setState({ selectedObjectId: BLOOM.objectId });

    render(<CardPreview />);

    expect(screen.getByText(TIME_LABEL)).toBeInTheDocument();
  });

  it('shows the counters of a card in the graveyard view and names them for a screen reader', () => {
    setState({ graveyards: [{ playerId: 'p1', cards: [BLOOM] }] });
    useUiStore.setState({ viewingZone: 'myGraveyard' });

    render(<ZoneOverlay />);

    expect(screen.getByText(TIME_LABEL)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: `Show Lotus Bloom, ${TIME_LABEL}` })).toBeInTheDocument();
  });

  it('names only the card in the graveyard view when it has no counters', () => {
    setState({ graveyards: [{ playerId: 'p1', cards: [{ ...BLOOM, counters: undefined }] }] });
    useUiStore.setState({ viewingZone: 'myGraveyard' });

    render(<ZoneOverlay />);

    expect(screen.getByRole('button', { name: 'Show Lotus Bloom' })).toBeInTheDocument();
  });
});
