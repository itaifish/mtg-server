export const WATCH_ROUTE = '/games/:gameId/watch';

export function watchPath(gameId: string): string {
  return `/games/${encodeURIComponent(gameId)}/watch`;
}

export function watchUrl(gameId: string, origin: string = globalThis.location?.origin ?? ''): string {
  return `${origin}${watchPath(gameId)}`;
}
