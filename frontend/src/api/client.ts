import type {
  ChoosePlayOrDrawRequest,
  ConcedeMatchRequest,
  CreateGameRequest,
  CreateGameResponse,
  GetBotOpponentResponse,
  GetCardResponse,
  GetGameStateRequest,
  GetGameStateResponse,
  GetLegalActionsRequest,
  GetLegalActionsResponse,
  JoinGameRequest,
  JoinGameResponse,
  LeaveGameRequest,
  LeaveGameResponse,
  ListGamesRequest,
  ListGamesResponse,
  ListImplementedCardsRequest,
  ListImplementedCardsResponse,
  MatchResponse,
  OfferRematchRequest,
  OfferRematchResponse,
  PingResponse,
  SetReadyRequest,
  SetReadyResponse,
  SubmitActionRequest,
  SubmitActionResponse,
  SubmitMatchDeckRequest,
} from '../types/api';

import type { MakeChoiceAction } from '../types/actions';
import { isTauri } from '../services/storage';
import { forgetPlayerToken, playerTokenFor, rememberPlayerToken } from './playerTokens';

const API_KEY_HEADER = 'x-api-key';
export const PLAYER_TOKEN_HEADER = 'x-mtg-player-token';
/** Carries the token of the player's seat in the lobby they offer for a rematch. */
export const LOBBY_TOKEN_HEADER = 'x-mtg-lobby-token';
const UNAUTHORIZED_STATUS = 401;
export const WRITE_UNCONFIRMED_STATUS = 503;
export const WRITE_UNCONFIRMED_ERROR = 'WriteUnconfirmedError';
const MISSING_TOKEN_MESSAGE = 'This client holds no player token for the game. Join the game again.';

/**
 * A poll waits for its request before it sends the next one, so a read the
 * server never answers would stop every later poll.
 */
export const READ_TIMEOUT_MS = 15_000;
const READ_METHOD = 'GET';

/** The Tauri HTTP plugin is not subject to CORS, so the Tauri app uses it in place of browser fetch. */
let tauriFetch: typeof globalThis.fetch | null = null;
async function getFetch(): Promise<typeof globalThis.fetch> {
  if (!isTauri()) return globalThis.fetch;
  if (!tauriFetch) {
    const mod = await import('@tauri-apps/plugin-http');
    tauriFetch = mod.fetch;
  }
  return tauriFetch;
}

export interface ApiClientConfig {
  baseUrl: string;
  apiKey?: string;
}

export type ApiErrorType =
  | 'ServerError'
  | 'NotFoundError'
  | 'GameFullError'
  | 'IllegalActionError'
  | 'UnauthorizedError'
  | 'ValidationException'
  /** The write may have landed. The client refetches before throwing. */
  | 'WriteUnconfirmedError'
  | 'Unknown';

export class ApiError extends Error {
  readonly status: number;
  readonly errorType: ApiErrorType;

  constructor(status: number, message: string, errorType: ApiErrorType) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
    this.errorType = errorType;
  }
}

const ERROR_TYPE_BY_STATUS: Record<number, ApiErrorType> = {
  400: 'IllegalActionError',
  [UNAUTHORIZED_STATUS]: 'UnauthorizedError',
  404: 'NotFoundError',
  409: 'GameFullError',
  500: 'ServerError',
  [WRITE_UNCONFIRMED_STATUS]: WRITE_UNCONFIRMED_ERROR,
};

function classifyError(status: number): ApiErrorType {
  const known = ERROR_TYPE_BY_STATUS[status];
  if (known) return known;
  return status >= 400 && status < 500 ? 'ValidationException' : 'Unknown';
}

/** Reads the game or match again after a write whose outcome is unknown. */
export type Resync = () => Promise<unknown>;

function gamePath(gameId: string, suffix = ''): string {
  return `/games/${encodeURIComponent(gameId)}${suffix}`;
}

function matchPath(matchId: string, suffix: string): string {
  return `/matches/${encodeURIComponent(matchId)}${suffix}`;
}

/** The token of a player this client created or joined as. */
function requirePlayerToken(gameId: string, playerId: string): string {
  const token = playerTokenFor(gameId, playerId);
  if (!token) {
    throw new ApiError(UNAUTHORIZED_STATUS, MISSING_TOKEN_MESSAGE, 'UnauthorizedError');
  }
  return token;
}

export class MtgApiClient {
  private readonly baseUrl: string;
  private readonly headers: Record<string, string>;

  constructor(config: ApiClientConfig) {
    this.baseUrl = config.baseUrl.replace(/\/$/, '');
    this.headers = { 'Content-Type': 'application/json' };
    if (config.apiKey) {
      this.headers[API_KEY_HEADER] = config.apiKey;
    }
  }

  private async request<T>(
    method: string,
    path: string,
    options: { body?: unknown; playerToken?: string; lobbyToken?: string; resync?: Resync } = {},
  ): Promise<T> {
    const { body, playerToken, lobbyToken, resync } = options;
    const tokenHeaders = {
      ...(playerToken !== undefined && { [PLAYER_TOKEN_HEADER]: playerToken }),
      ...(lobbyToken !== undefined && { [LOBBY_TOKEN_HEADER]: lobbyToken }),
    };
    const fetchFn = await getFetch();
    const res = await fetchFn(`${this.baseUrl}${path}`, {
      method,
      headers: { ...this.headers, ...tokenHeaders },
      body: body !== undefined ? JSON.stringify(body) : undefined,
      // An abandoned action can still apply on the server, so only reads time out.
      signal: method === READ_METHOD ? AbortSignal.timeout(READ_TIMEOUT_MS) : undefined,
    });

    if (!res.ok) {
      let message = res.statusText;
      try {
        const err: { message?: string } = await res.json();
        if (err.message) message = err.message;
      } catch {
        // The body is not JSON, so the status text is the message.
      }
      const error = new ApiError(res.status, message, classifyError(res.status));
      if (error.errorType === WRITE_UNCONFIRMED_ERROR && resync) {
        try {
          // A failed refetch still leaves the caller the server's message.
          // The next poll reads the state again.
          await resync();
        } catch {
          // The refetch failed too.
        }
      }
      throw error;
    }

    return res.json() as Promise<T>;
  }

  async ping(): Promise<PingResponse> {
    return this.request('GET', '/ping');
  }

  async createGame(req: CreateGameRequest): Promise<CreateGameResponse> {
    const res = await this.request<CreateGameResponse>('POST', '/games', {
      body: {
        format: req.format,
        gameName: req.gameName,
        playerName: req.playerName,
        decklist: req.decklist,
        sideboard: req.sideboard ?? [],
        timeBank: req.timeBank,
        matchLength: req.matchLength,
        botOpponent: req.botOpponent,
      },
    });
    rememberPlayerToken(res.gameId, res.playerId, res.playerToken);
    return res;
  }

  /** Whether the server can seat the trained bot as an opponent. */
  async getBotOpponent(): Promise<GetBotOpponentResponse> {
    return this.request('GET', '/bot-opponent');
  }

  async joinGame(req: JoinGameRequest): Promise<JoinGameResponse> {
    const res = await this.request<JoinGameResponse>('POST', gamePath(req.gameId, '/join'), {
      body: {
        playerName: req.playerName,
        decklist: req.decklist,
        sideboard: req.sideboard ?? [],
      },
    });
    rememberPlayerToken(req.gameId, res.playerId, res.playerToken);
    return res;
  }

  async setReady(req: SetReadyRequest): Promise<SetReadyResponse> {
    return this.request('POST', gamePath(req.gameId, '/ready'), {
      body: { playerId: req.playerId, ready: req.ready },
      playerToken: requirePlayerToken(req.gameId, req.playerId),
      resync: () => this.getGameState({ gameId: req.gameId, playerId: req.playerId }),
    });
  }

  /**
   * With `playerId`, the response includes that player's hand, provided this
   * client created or joined the game as that player. The server picks the
   * hand from the token, never from the player id.
   */
  async getGameState(req: GetGameStateRequest): Promise<GetGameStateResponse> {
    const params = new URLSearchParams();
    if (req.knownActionCount != null) {
      params.set('knownActionCount', String(req.knownActionCount));
    }
    const qs = params.toString();
    return this.request('GET', gamePath(req.gameId, qs ? `?${qs}` : ''), {
      playerToken: req.playerId ? playerTokenFor(req.gameId, req.playerId) : undefined,
    });
  }

  async submitAction(req: SubmitActionRequest): Promise<SubmitActionResponse> {
    return this.request('POST', gamePath(req.gameId, '/actions'), {
      body: {
        playerId: req.playerId,
        action: req.action,
        holdPriority: req.holdPriority,
        expectedActionCount: req.expectedActionCount,
      },
      playerToken: requirePlayerToken(req.gameId, req.playerId),
      resync: () => Promise.all([
        this.getGameState({ gameId: req.gameId, playerId: req.playerId }),
        this.getLegalActions({ gameId: req.gameId, playerId: req.playerId }),
      ]),
    });
  }

  /** CR 103.6: reveals a card from the opening hand, or begins the game with it on the battlefield. */
  async revealOpeningHand(
    gameId: string,
    playerId: string,
    objectId: number,
  ): Promise<SubmitActionResponse> {
    return this.submitAction({
      gameId,
      playerId,
      action: { revealOpeningHand: { objectId } },
    });
  }

  /** Answers the pending decision. The server rejects an answer for another player or kind. */
  async makeChoice(
    gameId: string,
    playerId: string,
    answer: MakeChoiceAction,
  ): Promise<SubmitActionResponse> {
    return this.submitAction({
      gameId,
      playerId,
      action: { makeChoice: answer },
    });
  }

  async getLegalActions(
    req: GetLegalActionsRequest,
  ): Promise<GetLegalActionsResponse> {
    const params = new URLSearchParams({ playerId: req.playerId });
    if (req.knownActionCount != null) {
      params.set('knownActionCount', String(req.knownActionCount));
    }
    return this.request('GET', gamePath(req.gameId, `/legal-actions?${params.toString()}`), {
      playerToken: requirePlayerToken(req.gameId, req.playerId),
    });
  }

  async listGames(req?: ListGamesRequest): Promise<ListGamesResponse> {
    const params = new URLSearchParams();
    if (req?.status) params.set('status', req.status);
    if (req?.search) params.set('search', req.search);
    if (req?.limit != null) params.set('limit', String(req.limit));
    if (req?.offset != null) params.set('offset', String(req.offset));
    const qs = params.toString();
    return this.request('GET', `/games${qs ? `?${qs}` : ''}`);
  }

  async leaveGame(req: LeaveGameRequest): Promise<LeaveGameResponse> {
    const res = await this.request<LeaveGameResponse>('POST', gamePath(req.gameId, '/leave'), {
      body: { playerId: req.playerId },
      playerToken: requirePlayerToken(req.gameId, req.playerId),
    });
    forgetPlayerToken(req.gameId, req.playerId);
    return res;
  }

  async getCardImage(oracleId: string, version?: string): Promise<{ imageUrl: string }> {
    const params = new URLSearchParams();
    if (version) params.set('version', version);
    const qs = params.toString();
    return this.request('GET', `/cards/${encodeURIComponent(oracleId)}/image${qs ? `?${qs}` : ''}`);
  }

  /** Printed card data by exact name. Public, so no player token is sent. */
  async getCard(cardName: string): Promise<GetCardResponse> {
    const params = new URLSearchParams({ name: cardName });
    return this.request('GET', `/cards/lookup?${params.toString()}`);
  }

  /** One page of the cards the server can play, sorted by name. */
  async listImplementedCards(
    req: ListImplementedCardsRequest = {},
  ): Promise<ListImplementedCardsResponse> {
    const params = new URLSearchParams();
    if (req.limit != null) params.set('limit', String(req.limit));
    if (req.offset != null) params.set('offset', String(req.offset));
    const qs = params.toString();
    return this.request('GET', `/cards${qs ? `?${qs}` : ''}`);
  }

  /**
   * The match a game belongs to. With `playerId`, the response includes that
   * player's deck, provided this client holds the player's token for the game.
   */
  async getMatch(gameId: string, playerId?: string): Promise<MatchResponse> {
    return this.request('GET', gamePath(gameId, '/match'), {
      playerToken: playerId ? playerTokenFor(gameId, playerId) : undefined,
    });
  }

  async submitMatchDeck(req: SubmitMatchDeckRequest): Promise<MatchResponse> {
    return this.request('POST', matchPath(req.matchId, '/deck'), {
      body: { playerId: req.playerId, decklist: req.deck.decklist, sideboard: req.deck.sideboard },
      playerToken: requirePlayerToken(req.gameId, req.playerId),
      resync: () => this.getMatch(req.gameId, req.playerId),
    });
  }

  async choosePlayOrDraw(req: ChoosePlayOrDrawRequest): Promise<MatchResponse> {
    return this.request('POST', matchPath(req.matchId, '/play-order'), {
      body: { playerId: req.playerId, choice: req.choice },
      playerToken: requirePlayerToken(req.gameId, req.playerId),
      resync: () => this.getMatch(req.gameId, req.playerId),
    });
  }

  async concedeMatch(req: ConcedeMatchRequest): Promise<MatchResponse> {
    return this.request('POST', matchPath(req.matchId, '/concede'), {
      body: { playerId: req.playerId },
      playerToken: requirePlayerToken(req.gameId, req.playerId),
      resync: () => this.getMatch(req.gameId, req.playerId),
    });
  }

  /**
   * Records the lobby the server keeps for a rematch of a finished game. An
   * offer carries the lobby this player opened; no offer reads the lobby
   * the server holds. The server answers with that lobby, or no lobby while
   * no player has offered one.
   *
   * The player token is the one of the finished game. An offer also carries
   * the token of this player's seat in the offered lobby, because the server
   * records only a lobby the player sits in.
   */
  async offerRematch(req: OfferRematchRequest): Promise<OfferRematchResponse> {
    const offer = req.rematchGameId === undefined
      ? {}
      : {
        body: { rematchGameId: req.rematchGameId },
        lobbyToken: requirePlayerToken(req.rematchGameId, req.lobbyPlayerId ?? req.playerId),
      };
    return this.request('POST', gamePath(req.gameId, '/rematch'), {
      body: { playerId: req.playerId, ...offer.body },
      lobbyToken: offer.lobbyToken,
      playerToken: requirePlayerToken(req.gameId, req.playerId),
      resync: () => this.getMatch(req.gameId, req.playerId),
    });
  }

  /** Fetches a full URL the same way as API requests: the Tauri HTTP plugin in the Tauri app, browser fetch otherwise. */
  async fetchRaw(url: string): Promise<Response> {
    const fetchFn = await getFetch();
    return fetchFn(url);
  }
}
