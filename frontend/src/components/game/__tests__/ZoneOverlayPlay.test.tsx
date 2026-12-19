import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ZoneOverlay } from '../ZoneOverlay';
import { ExileButton } from '../ExileButton';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { CastWay, GameStatus, LegalActionType } from '@/types/enums';
import type { CardInfo, GetGameStateResponse } from '@/types/api';
import type { LegalAction } from '@/types/models';
import { axe } from '@/test/axe';

vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('@/hooks/useGameActions', () => ({ useGameActions: () => ({ playLand: vi.fn() }) }));

const ME = 'p1';
const OPPONENT = 'p2';
const FLASHBACK_COST = ['{4}', '{R}'];
const CAST_FROM_GRAVEYARD = /^Cast Past in Flames from your graveyard/;

function card(objectId: number, name: string): CardInfo {
  return { objectId, name, oracleId: name, cardTypes: ['Sorcery'], manaValue: 4, manaCost: ['{3}', '{R}'] };
}

const PAST_IN_FLAMES = card(11, 'Past in Flames');
const SECOND_PAST_IN_FLAMES = card(12, 'Past in Flames');
const GRAPESHOT = card(13, 'Grapeshot');
const EXILED = card(21, 'Wish');

const FLASHBACK: LegalAction = {
  actionType: LegalActionType.CAST_SPELL,
  objectId: PAST_IN_FLAMES.objectId,
  manaCost: FLASHBACK_COST,
  alternativeCosts: [{ castWay: CastWay.FLASHBACK, manaCost: FLASHBACK_COST }],
};

function setGame(legalActions: LegalAction[], graveyard: CardInfo[], exile: CardInfo[] = []) {
  useGameStore.setState({
    gameState: {
      gameId: 'g1',
      status: GameStatus.IN_PROGRESS,
      players: [{ playerId: ME, lifeTotal: 20 }],
      turnNumber: 3,
      actionCount: 7,
      graveyards: [{ playerId: ME, cards: graveyard }, { playerId: OPPONENT, cards: [] }],
      exile,
    } as GetGameStateResponse,
    legalActions,
  });
}

describe('playing cards from a zone overlay', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useUiStore.getState().reset();
    useLobbyStore.setState({ playerId: ME, gameId: 'g1' });
  });

  it('casts a flashback card with a click on it in the graveyard', async () => {
    const user = userEvent.setup();
    setGame([FLASHBACK], [PAST_IN_FLAMES, GRAPESHOT]);
    useUiStore.setState({ viewingZone: 'myGraveyard' });
    render(<ZoneOverlay />);

    await user.click(screen.getByRole('button', { name: CAST_FROM_GRAVEYARD }));

    expect(useUiStore.getState().pendingCast).toMatchObject({ objectId: PAST_IN_FLAMES.objectId, manaCost: FLASHBACK_COST });
    expect(useUiStore.getState().viewingZone).toBeNull();
  });

  it('casts the card with a click on its face when it has one way to be cast', async () => {
    const user = userEvent.setup();
    setGame([FLASHBACK], [PAST_IN_FLAMES]);
    useUiStore.setState({ viewingZone: 'myGraveyard' });
    render(<ZoneOverlay />);

    await user.click(screen.getByText(PAST_IN_FLAMES.name));

    expect(useUiStore.getState().pendingCast).toMatchObject({ objectId: PAST_IN_FLAMES.objectId });
  });

  it('only shows a card that cannot be played now', () => {
    setGame([FLASHBACK], [PAST_IN_FLAMES, GRAPESHOT]);
    useUiStore.setState({ viewingZone: 'myGraveyard' });
    render(<ZoneOverlay />);

    expect(screen.getByRole('button', { name: 'Show Grapeshot' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /^Cast Grapeshot/ })).not.toBeInTheDocument();
  });

  it('gives each copy of a playable card a way to cast it', () => {
    setGame([FLASHBACK], [PAST_IN_FLAMES, SECOND_PAST_IN_FLAMES]);
    useUiStore.setState({ viewingZone: 'myGraveyard' });
    render(<ZoneOverlay />);

    expect(screen.getAllByRole('button', { name: CAST_FROM_GRAVEYARD })).toHaveLength(2);
  });

  it('keeps the cast buttons off while another cast is in progress', () => {
    setGame([FLASHBACK], [PAST_IN_FLAMES]);
    useUiStore.setState({ viewingZone: 'myGraveyard', pendingCast: { objectId: 99, cardName: 'Other', manaValue: 1 } });
    render(<ZoneOverlay />);

    expect(screen.getByRole('button', { name: CAST_FROM_GRAVEYARD })).toBeDisabled();
  });

  it('lists the cards in exile from the exile button', async () => {
    const user = userEvent.setup();
    setGame([], [], [EXILED]);
    render(<><ExileButton /><ZoneOverlay /></>);

    await user.click(screen.getByRole('button', { name: 'Exile 1' }));

    const dialog = screen.getByRole('dialog', { name: 'Exile' });
    expect(dialog).toHaveTextContent('Exile (1)');
    expect(screen.getByRole('button', { name: 'Show Wish' })).toBeInTheDocument();
  });

  it('has no accessibility violations with a playable card', async () => {
    setGame([FLASHBACK], [PAST_IN_FLAMES, GRAPESHOT]);
    useUiStore.setState({ viewingZone: 'myGraveyard' });
    const { container } = render(<ZoneOverlay />);
    expect(await axe(container)).toHaveNoViolations();
  });
});
