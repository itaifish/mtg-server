import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { CardPreview, CARD_PREVIEW_LABEL } from '../CardPreview';
import { TableSummary, TABLE_SUMMARY_LABEL } from '../TableSummary';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useUiStore } from '@/stores/uiStore';
import type { CardInfo, GetGameStateResponse, PermanentInfo } from '@/types/api';
import { FACE_DOWN_NAME } from '@/utils/faceDown';
import { GAME_ID, IN_GAME, ME, OPPONENT } from './gameA11yFixtures';

vi.mock('@/hooks/useCardImage', () => ({ useCardImage: () => undefined }));
vi.mock('../useCardOracle', () => ({ useCardOracle: () => ({ data: null, loading: false }) }));

const MANIFESTED = 61;
const RIDER_NAME = 'Allosaurus Rider';
const RIDER: CardInfo = {
  objectId: MANIFESTED,
  name: RIDER_NAME,
  oracleId: 'oracle-rider',
  cardTypes: ['Creature'],
  manaCost: ['{5}', '{G}', '{G}'],
  manaValue: 7,
};

function faceDown(controller: string, faceDownCard?: CardInfo): PermanentInfo {
  return {
    objectId: MANIFESTED, name: FACE_DOWN_NAME, oracleId: '', controller, owner: controller,
    cardTypes: ['Creature'], subtypes: [], power: 2, toughness: 2,
    tapped: false, summoningSick: false, damageMarked: 0, counters: [], keywords: [],
    ...(faceDownCard ? { faceDownCard } : {}),
  };
}

function withFaceDown(permanent: PermanentInfo): GetGameStateResponse {
  return { ...IN_GAME, battlefield: [permanent] };
}

function seatAs(viewer: string, state: GetGameStateResponse) {
  useLobbyStore.setState({ gameId: GAME_ID, playerId: viewer });
  useGameStore.setState({ gameState: state });
}

async function summaryRow(groupName: string): Promise<string | null> {
  await userEvent.click(screen.getByRole('button', { name: TABLE_SUMMARY_LABEL }));
  const summary = screen.getByRole('region', { name: TABLE_SUMMARY_LABEL });
  const group = within(summary).getByRole('group', { name: groupName });
  return within(group).getByRole('listitem').textContent;
}

describe('a face-down permanent (CR 708.5)', () => {
  beforeEach(() => {
    useGameStore.getState().reset();
    useUiStore.getState().reset();
  });

  it('names the card to its controller in the table as text', async () => {
    seatAs(ME, withFaceDown(faceDown(ME, RIDER)));
    render(<TableSummary />);

    expect(await summaryRow('Your battlefield')).toBe(`${FACE_DOWN_NAME} 2/2, Face down: ${RIDER_NAME}`);
  });

  it('names the card to its controller in the card preview, and does not call it a token', () => {
    seatAs(ME, withFaceDown(faceDown(ME, RIDER)));
    useUiStore.setState({ selectedObjectId: MANIFESTED });
    render(<CardPreview />);

    const preview = screen.getByRole('region', { name: CARD_PREVIEW_LABEL });
    expect(within(preview).getByText(`Face down: ${RIDER_NAME}`)).toBeInTheDocument();
    expect(within(preview).queryByText('Token')).not.toBeInTheDocument();
  });

  it('shows the opponent only that the permanent is face down', async () => {
    seatAs(OPPONENT, withFaceDown(faceDown(ME)));
    render(<TableSummary />);

    expect(await summaryRow("Alice's battlefield")).toBe(`${FACE_DOWN_NAME} 2/2, face down`);
  });

  it('never renders the card for a viewer who does not control the permanent, even if a state carries it', async () => {
    seatAs(OPPONENT, withFaceDown(faceDown(ME, RIDER)));
    useUiStore.setState({ selectedObjectId: MANIFESTED });
    render(<><TableSummary /><CardPreview /></>);
    await summaryRow("Alice's battlefield");

    expect(screen.queryByText(new RegExp(RIDER_NAME))).not.toBeInTheDocument();
  });

  it('never renders the card for a spectator', () => {
    seatAs('spectator', withFaceDown(faceDown(ME, RIDER)));
    useUiStore.setState({ selectedObjectId: MANIFESTED });
    render(<CardPreview />);

    expect(screen.getByRole('region', { name: CARD_PREVIEW_LABEL })).not.toHaveTextContent(RIDER_NAME);
  });
});
