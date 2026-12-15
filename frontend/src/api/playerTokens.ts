/**
 * The secret player tokens the server issued to this client. The server
 * accepts a request for a player only when the request carries that player's
 * token. Tokens stay in memory, so a page reload ends the session.
 */
const tokens = new Map<string, string>();

function seatKey(gameId: string, playerId: string): string {
  return `${gameId}/${playerId}`;
}

export function rememberPlayerToken(gameId: string, playerId: string, token: string): void {
  tokens.set(seatKey(gameId, playerId), token);
}

export function playerTokenFor(gameId: string, playerId: string): string | undefined {
  return tokens.get(seatKey(gameId, playerId));
}

export function forgetPlayerToken(gameId: string, playerId: string): void {
  tokens.delete(seatKey(gameId, playerId));
}

export function forgetAllPlayerTokens(): void {
  tokens.clear();
}
