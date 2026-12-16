/** The lobby query parameter that opens the join screen for a game. */
export const JOIN_QUERY_PARAM = 'join';

export function invitePath(gameId: string): string {
  return `/?${new URLSearchParams({ [JOIN_QUERY_PARAM]: gameId }).toString()}`;
}

export function inviteUrl(gameId: string, origin: string = globalThis.location?.origin ?? ''): string {
  return `${origin}${invitePath(gameId)}`;
}
