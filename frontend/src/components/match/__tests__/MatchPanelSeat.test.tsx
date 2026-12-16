import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter, Route, Routes, useParams } from 'react-router-dom';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { MtgApiClient, PLAYER_TOKEN_HEADER } from '@/api/client';
import { ApiClientContext } from '@/api/hooks';
import { forgetAllPlayerTokens, playerTokenFor, rememberPlayerToken } from '@/api/playerTokens';
import { createConcede, createPassPriority } from '@/types/actions';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus, MatchStatus } from '@/types/enums';
import type { GetGameStateResponse, MatchView } from '@/types/api';
import { MatchPanel } from '../MatchPanel';
import { ALICE, BOB, FIRST_GAME, SECOND_GAME, sideboardingMatch } from './fixtures';

const TOKEN = 'alice-token';
const BASE_URL = 'http://localhost:13734';
const OK_STATUS = 200;
const NOT_FOUND_STATUS = 404;

interface Reply {
  status: number;
  body: unknown;
}

type Route = (method: string, path: string) => Reply | undefined;

interface Sent {
  method: string;
  path: string;
  token: string | undefined;
}

function finishedGame(gameId: string): GetGameStateResponse {
  const player = (playerId: string, name: string) => ({
    playerId, name, lifeTotal: 20, ready: true, handSize: 7, librarySize: 53, poisonCounters: 0, mulliganCount: 0, hasKept: true, energy: 0,
  });
  return { gameId, status: GameStatus.FINISHED, players: [player(ALICE, 'Alice'), player(BOB, 'Bob')], turnNumber: 6, actionCount: 40 };
}

function secondGameMatch(): MatchView {
  return sideboardingMatch({
    status: MatchStatus.IN_GAME,
    games: [
      { gameNumber: 1, gameId: FIRST_GAME, finished: true, winnerId: BOB },
      { gameNumber: 2, gameId: SECOND_GAME, finished: false },
    ],
    currentGameId: SECOND_GAME,
  });
}

/** Answers requests by route and records the path and player token of each. */
function fakeServer(route: Route): Sent[] {
  const sent: Sent[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation(async (input, init) => {
    const path = String(input).slice(BASE_URL.length);
    const method = init?.method ?? 'GET';
    const headers = (init?.headers ?? {}) as Record<string, string>;
    sent.push({ method, path, token: headers[PLAYER_TOKEN_HEADER] });
    const reply = route(method, path) ?? { status: NOT_FOUND_STATUS, body: { message: 'not found' } };
    return {
      ok: reply.status === OK_STATUS,
      status: reply.status,
      statusText: '',
      json: () => Promise.resolve(reply.body),
    } as Response;
  });
  return sent;
}

const ok = (body: unknown): Reply => ({ status: OK_STATUS, body });
const notFound = (): Reply => ({ status: NOT_FOUND_STATUS, body: { message: 'game is not part of a match' } });

function GameRoute() {
  const { gameId } = useParams<{ gameId: string }>();
  return <div data-testid="game-route">{gameId}</div>;
}

function renderPanel(client: MtgApiClient, gameId = FIRST_GAME) {
  return render(
    <ApiClientContext.Provider value={client}>
      <MemoryRouter initialEntries={[`/game/${gameId}`]}>
        <MatchPanel gameId={gameId} playerId={ALICE} seatOver />
        <Routes>
          <Route path="/game/:gameId" element={<GameRoute />} />
        </Routes>
      </MemoryRouter>
    </ApiClientContext.Provider>,
  );
}

describe('MatchPanel seat across the games of a match', () => {
  let client: MtgApiClient;

  beforeEach(() => {
    vi.restoreAllMocks();
    localStorage.clear();
    sessionStorage.clear();
    forgetAllPlayerTokens();
    useGameStore.getState().reset();
    rememberPlayerToken(FIRST_GAME, ALICE, TOKEN);
    client = new MtgApiClient({ baseUrl: BASE_URL });
  });

  afterEach(() => {
    useGameStore.getState().reset();
  });

  it('submits the deck with the token of the finished game 1 and moves to game 2', async () => {
    let match = sideboardingMatch();
    const sent = fakeServer((method, path) => {
      if (path === `/games/${FIRST_GAME}/actions`) return ok({});
      if (path.startsWith(`/games/${FIRST_GAME}?`) || path === `/games/${FIRST_GAME}`) return ok(finishedGame(FIRST_GAME));
      if (path === `/games/${FIRST_GAME}/match`) return ok({ match });
      if (method === 'POST' && path === `/matches/${match.matchId}/deck`) {
        match = secondGameMatch();
        return ok({ match });
      }
      return undefined;
    });

    await useGameStore.getState().submitAction(client, FIRST_GAME, ALICE, createPassPriority());
    expect(useGameStore.getState().gameState?.status).toBe(GameStatus.FINISHED);
    expect(useGameStore.getState().pollingInterval).toBeNull();

    renderPanel(client);
    await userEvent.click(await screen.findByRole('button', { name: 'Submit deck' }));

    await waitFor(() => expect(screen.getByTestId('game-route').textContent).toBe(SECOND_GAME));
    expect(useLobbyStore.getState().gameId).toBe(SECOND_GAME);
    expect(useLobbyStore.getState().playerId).toBe(ALICE);
    const deckRequest = sent.find((request) => request.path === `/matches/${match.matchId}/deck`);
    expect(deckRequest?.token).toBe(TOKEN);
    const matchRead = sent.find((request) => request.path === `/games/${FIRST_GAME}/match`);
    expect(matchRead?.token).toBe(TOKEN);
    expect(playerTokenFor(SECOND_GAME, ALICE)).toBe(TOKEN);
  });

  it('keeps the token after conceding one game of the match', async () => {
    fakeServer((_method, path) => {
      if (path === `/games/${FIRST_GAME}/actions`) return ok({});
      if (path.startsWith(`/games/${FIRST_GAME}`)) return ok(finishedGame(FIRST_GAME));
      return undefined;
    });

    await useGameStore.getState().submitAction(client, FIRST_GAME, ALICE, createConcede());

    expect(playerTokenFor(FIRST_GAME, ALICE)).toBe(TOKEN);
  });

  it('keeps the token of a finished game outside any match for a rematch', async () => {
    const sent = fakeServer(() => notFound());

    renderPanel(client);

    await waitFor(() => expect(sent.length).toBeGreaterThan(0));
    expect(playerTokenFor(FIRST_GAME, ALICE)).toBe(TOKEN);
  });

  it('keeps the token while a game outside any match runs', async () => {
    const sent = fakeServer(() => notFound());

    renderPanel(client);

    await waitFor(() => expect(sent.length).toBeGreaterThan(0));
    await act(async () => {});
    expect(playerTokenFor(FIRST_GAME, ALICE)).toBe(TOKEN);
  });

  it('keeps the tokens of every game for a rematch once the match is over', async () => {
    rememberPlayerToken(SECOND_GAME, ALICE, TOKEN);
    const finished = { ...secondGameMatch(), status: MatchStatus.FINISHED, currentGameId: SECOND_GAME };
    const sent = fakeServer((_method, path) => (path === `/games/${SECOND_GAME}/match` ? ok({ match: finished }) : undefined));

    renderPanel(client, SECOND_GAME);

    await waitFor(() => expect(sent.length).toBeGreaterThan(0));
    expect(playerTokenFor(SECOND_GAME, ALICE)).toBe(TOKEN);
    expect(playerTokenFor(FIRST_GAME, ALICE)).toBe(TOKEN);
  });

  it('keeps the finished token after the match ends so the real client can offer a rematch', async () => {
    rememberPlayerToken(SECOND_GAME, ALICE, TOKEN);
    const finished = {
      ...secondGameMatch(),
      status: MatchStatus.FINISHED,
      currentGameId: SECOND_GAME,
      winnerId: BOB,
    };
    const sent = fakeServer((_method, path) => {
      if (path === `/games/${SECOND_GAME}/match`) return ok({ match: finished });
      if (path === `/games/${SECOND_GAME}/rematch`) return ok({ rematchGameId: 'lobby' });
      return undefined;
    });

    renderPanel(client, SECOND_GAME);
    await waitFor(() => expect(sent.some((request) => request.path === `/games/${SECOND_GAME}/match`)).toBe(true));
    expect(playerTokenFor(SECOND_GAME, ALICE)).toBe(TOKEN);

    await expect(client.offerRematch({ gameId: SECOND_GAME, playerId: ALICE })).resolves.toEqual({ rematchGameId: 'lobby' });
    const offer = sent.find((request) => request.path === `/games/${SECOND_GAME}/rematch`);
    expect(offer?.token).toBe(TOKEN);
  });
});
