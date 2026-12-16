import { beforeEach, describe, expect, it, vi } from 'vitest';
import { LOBBY_TOKEN_HEADER, MtgApiClient, PLAYER_TOKEN_HEADER } from '@/api/client';
import { forgetAllPlayerTokens, playerTokenFor, rememberPlayerToken } from '@/api/playerTokens';
import { useLobbyStore } from '@/stores/lobbyStore';
import type { RematchContext } from '@/stores/lobbyStore';
import { GameFormat } from '@/types/enums';
import { startRematch } from '../rematch';

const BASE_URL = 'http://localhost:13734';
const FINISHED = 'finished-game';
const FINISHED_PLAYER = 'finished-player';
const FINISHED_TOKEN = 'finished-token';
const OUR_LOBBY = 'our-lobby';
const OUR_LOBBY_PLAYER = 'our-lobby-player';
const OUR_LOBBY_TOKEN = 'our-lobby-token';
const THEIR_LOBBY = 'their-lobby';
const THEIR_LOBBY_PLAYER = 'their-lobby-player';
const DECK = [{ cardName: 'Mountain', count: 20 }];
const SIDEBOARD = [{ cardName: 'Blood Moon', count: 2 }];

interface Call {
  method: string;
  path: string;
  headers: Record<string, string>;
  body: Record<string, unknown> | undefined;
}

type Reply = { status: number; body: unknown };
type Route = (call: Call) => Reply | undefined;

const ok = (body: unknown): Reply => ({ status: 200, body });
const notFound = (): Reply => ({ status: 404, body: { message: 'not found' } });

function fakeServer(route: Route): Call[] {
  const calls: Call[] = [];
  vi.spyOn(globalThis, 'fetch').mockImplementation(async (input, init) => {
    const method = init?.method ?? 'GET';
    const path = String(input).slice(BASE_URL.length);
    const headers = (init?.headers ?? {}) as Record<string, string>;
    const body = init?.body === undefined ? undefined : JSON.parse(String(init.body)) as Record<string, unknown>;
    const call = { method, path, headers, body };
    calls.push(call);
    const reply = route(call) ?? notFound();
    return {
      ok: reply.status >= 200 && reply.status < 300,
      status: reply.status,
      statusText: '',
      json: () => Promise.resolve(reply.body),
    } as Response;
  });
  return calls;
}

function rematchRequests(calls: Call[]): Call[] {
  return calls.filter((call) => call.method === 'POST' && call.path === `/games/${FINISHED}/rematch`);
}

const noWait = () => Promise.resolve();

function setFinishedSeat() {
  useLobbyStore.setState({
    gameId: FINISHED,
    playerId: FINISHED_PLAYER,
    playerName: 'Alice',
    lastSetup: {
      format: GameFormat.MODERN,
      gameName: 'Friday Night',
      decklist: DECK,
      sideboard: SIDEBOARD,
    },
  });
}

function matchLookup(call: Call): Reply | undefined {
  if (call.path === `/games/${FINISHED}/match`) return notFound();
  return undefined;
}

describe('rematch with the real API client', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    localStorage.clear();
    sessionStorage.clear();
    forgetAllPlayerTokens();
    useLobbyStore.getState().reset();
    rememberPlayerToken(FINISHED, FINISHED_PLAYER, FINISHED_TOKEN);
    setFinishedSeat();
  });

  it('offers the lobby the server answered with and keeps the finished token', async () => {
    const calls = fakeServer((call) => {
      if (matchLookup(call)) return matchLookup(call);
      if (call.method === 'POST' && call.path === '/games') {
        return ok({ gameId: OUR_LOBBY, playerId: OUR_LOBBY_PLAYER, playerToken: OUR_LOBBY_TOKEN });
      }
      if (call.path === `/games/${FINISHED}/rematch`) return ok({});
      return undefined;
    });
    const client = new MtgApiClient({ baseUrl: BASE_URL });

    await expect(startRematch(client, FINISHED, noWait)).resolves.toEqual({ kind: 'created', gameId: OUR_LOBBY });

    // One read and one offer. The old code read the recorded lobby a second
    // time after the offer instead of using the answer.
    expect(rematchRequests(calls)).toHaveLength(2);
    const offer = rematchRequests(calls)[1];
    expect(offer.body).toEqual({ playerId: FINISHED_PLAYER, rematchGameId: OUR_LOBBY });
    expect(offer.headers[PLAYER_TOKEN_HEADER]).toBe(FINISHED_TOKEN);
    expect(offer.headers[LOBBY_TOKEN_HEADER]).toBe(OUR_LOBBY_TOKEN);
    expect(useLobbyStore.getState().rematchContext).toEqual({
      gameId: FINISHED,
      finishedGameId: FINISHED,
      finishedPlayerId: FINISHED_PLAYER,
      lobbyGameId: OUR_LOBBY,
    });
    expect(playerTokenFor(FINISHED, FINISHED_PLAYER)).toBe(FINISHED_TOKEN);
  });

  it('joins the lobby the offer answer names when the server kept the other one', async () => {
    const calls = fakeServer((call) => {
      if (matchLookup(call)) return matchLookup(call);
      if (call.method === 'POST' && call.path === '/games') {
        return ok({ gameId: OUR_LOBBY, playerId: OUR_LOBBY_PLAYER, playerToken: OUR_LOBBY_TOKEN });
      }
      if (call.path === `/games/${FINISHED}/rematch`) {
        return ok(call.body?.rematchGameId === undefined ? {} : { rematchGameId: THEIR_LOBBY });
      }
      if (call.method === 'POST' && call.path === `/games/${OUR_LOBBY}/leave`) return ok({});
      if (call.method === 'POST' && call.path === `/games/${THEIR_LOBBY}/join`) {
        return ok({ playerId: THEIR_LOBBY_PLAYER, playerToken: 'their-lobby-token' });
      }
      return undefined;
    });
    const client = new MtgApiClient({ baseUrl: BASE_URL });

    await expect(startRematch(client, FINISHED, noWait)).resolves.toEqual({ kind: 'joined', gameId: THEIR_LOBBY });

    const store = useLobbyStore.getState();
    expect(store.gameId).toBe(THEIR_LOBBY);
    expect(store.lastSetup?.gameName).toBe('Friday Night (rematch finished)');
    expect(store.lastSetup?.decklist).toEqual(DECK);
    expect(store.rematchContext?.lobbyGameId).toBe(THEIR_LOBBY);
    expect(rematchRequests(calls)).toHaveLength(2);
  });

  it('forgets the finished token when the rematch ends or the player goes back to the lobby', () => {
    rememberPlayerToken(OUR_LOBBY, OUR_LOBBY_PLAYER, OUR_LOBBY_TOKEN);
    useLobbyStore.setState({
      gameId: OUR_LOBBY,
      playerId: OUR_LOBBY_PLAYER,
      rematchContext: {
        gameId: FINISHED,
        finishedGameId: FINISHED,
        finishedPlayerId: FINISHED_PLAYER,
        lobbyGameId: OUR_LOBBY,
      },
    });

    useLobbyStore.getState().endRematch();

    expect(playerTokenFor(FINISHED, FINISHED_PLAYER)).toBeUndefined();
    expect(useLobbyStore.getState().rematchContext).toBeNull();

    rememberPlayerToken(FINISHED, FINISHED_PLAYER, FINISHED_TOKEN);
    useLobbyStore.setState({ gameId: FINISHED, playerId: FINISHED_PLAYER });
    useLobbyStore.getState().reset();
    expect(playerTokenFor(FINISHED, FINISHED_PLAYER)).toBeUndefined();
  });

  it('asks with the finished player id on a yield poll and keeps lastSetup after joining', async () => {
    const context: RematchContext = {
      gameId: FINISHED,
      finishedGameId: FINISHED,
      finishedPlayerId: FINISHED_PLAYER,
      lobbyGameId: OUR_LOBBY,
    };
    useLobbyStore.setState({
      gameId: OUR_LOBBY,
      playerId: OUR_LOBBY_PLAYER,
      playerName: 'Alice',
      rematchContext: context,
    });
    rememberPlayerToken(OUR_LOBBY, OUR_LOBBY_PLAYER, OUR_LOBBY_TOKEN);
    const calls = fakeServer((call) => {
      if (call.method === 'GET' && call.path.startsWith(`/games/${OUR_LOBBY}`)) {
        return ok({ gameId: OUR_LOBBY, status: 'WAITING_FOR_PLAYERS', players: [{ playerId: OUR_LOBBY_PLAYER }], turnNumber: 0, actionCount: 0 });
      }
      if (call.path === `/games/${FINISHED}/rematch`) return ok({ rematchGameId: THEIR_LOBBY });
      if (call.method === 'POST' && call.path === `/games/${OUR_LOBBY}/leave`) return ok({});
      if (call.method === 'POST' && call.path === `/games/${THEIR_LOBBY}/join`) {
        return ok({ playerId: THEIR_LOBBY_PLAYER, playerToken: 'their-lobby-token' });
      }
      return undefined;
    });
    const client = new MtgApiClient({ baseUrl: BASE_URL });

    await expect(useLobbyStore.getState().yieldRematch(client)).resolves.toBe(THEIR_LOBBY);

    const ask = rematchRequests(calls)[0];
    expect(ask.body).toEqual({ playerId: FINISHED_PLAYER });
    expect(ask.headers[PLAYER_TOKEN_HEADER]).toBe(FINISHED_TOKEN);
    expect(ask.headers[LOBBY_TOKEN_HEADER]).toBeUndefined();
    expect(useLobbyStore.getState().gameId).toBe(THEIR_LOBBY);
    expect(useLobbyStore.getState().lastSetup?.decklist).toEqual(DECK);
    expect(useLobbyStore.getState().rematchContext?.lobbyGameId).toBe(THEIR_LOBBY);
  });
});
