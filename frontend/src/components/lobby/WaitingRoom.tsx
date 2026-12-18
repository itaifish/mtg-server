import { useEffect, useMemo } from 'react';
import { useNavigate } from 'react-router-dom';
import { useApiClient } from '@/api/hooks';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useGameStore } from '@/stores/gameStore';
import { usePoll } from '@/hooks/usePoll';
import { Button, ErrorBanner, LoadingSpinner } from '@/components/shared';
import { SEATS_PER_GAME } from '@/utils/gameStatusLabels';
import type { GetGameStateResponse } from '@/types/api';
import { InviteLinkField } from './InviteLinkField';
import { WatchLinkField } from './WatchLinkField';

export const WAITING_ROOM_POLL_MS = 2000;

export const UNLISTED_REMATCH_HINT =
  'Waiting for your opponent to press Rematch. This lobby is not in the lobby list; send the invite link to play someone else.';

/** `unlisted` is true for a rematch lobby, which the server leaves out of the lobby list while it waits. */
export function waitingRoomHint(
  gameState: GetGameStateResponse | null,
  playerId: string | null,
  unlisted = false,
): string {
  if (!gameState) return 'Loading the game...';
  if (gameState.players.length < SEATS_PER_GAME) {
    return unlisted
      ? UNLISTED_REMATCH_HINT
      : 'Waiting for an opponent. Send them the invite link, or they can join this game from the lobby list.';
  }
  const me = gameState.players.find((p) => p.playerId === playerId);
  if (me?.ready) return 'You are ready. The game starts when your opponent is ready too.';
  return 'Both seats are taken. Press "I am ready" when you want to start.';
}

export function WaitingRoom() {
  const client = useApiClient();
  const { gameId, playerId, error, clearError } = useLobbyStore();
  const unlisted = useLobbyStore((s) => s.rematchContext !== null && s.rematchContext.lobbyGameId === s.gameId);
  const { gameState, fetchGameState } = useGameStore();
  const navigate = useNavigate();

  const loadGame = useMemo(
    () => (gameId ? () => fetchGameState(client, gameId, playerId ?? undefined) : null),
    [client, gameId, playerId, fetchGameState],
  );
  usePoll(loadGame, WAITING_ROOM_POLL_MS);

  useEffect(() => {
    if (gameState && gameState.status !== 'WAITING_FOR_PLAYERS' && gameId) {
      // The lobby started. The finished game's token has no further use.
      useLobbyStore.getState().endRematch();
      navigate(`/game/${gameId}`);
    }
  }, [gameState, gameId, navigate]);

  if (!gameId) return null;
  const isReady = gameState?.players.some((p) => p.playerId === playerId && p.ready) ?? false;

  const handleReady = () => {
    useLobbyStore.getState().setReady(client, true);
  };

  const handleLeave = () => {
    useLobbyStore.getState().leaveGame(client);
  };

  return (
    <main className="panel page-container" style={{ display: 'flex', flexDirection: 'column', gap: '16px', padding: '24px', maxWidth: '500px', margin: '0 auto' }}>
      <h1 className="heading-md">Waiting Room</h1>
      {error && <ErrorBanner message={error} onDismiss={clearError} />}
      <p role="status" aria-live="polite">{waitingRoomHint(gameState, playerId, unlisted)}</p>
      <p style={{ color: 'var(--color-text-muted)', fontSize: '0.8rem' }}>Game ID: {gameId}</p>
      <InviteLinkField gameId={gameId} />
      <WatchLinkField gameId={gameId} />
      {gameState ? (
        <div style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
          {gameState.players.map((p) => (
            <div key={p.playerId} style={{ display: 'flex', justifyContent: 'space-between', padding: '8px 12px', background: 'var(--color-surface)', borderRadius: 'var(--radius)' }}>
              <span>{p.name}</span>
              <span style={{ color: p.ready ? 'var(--color-success)' : 'var(--color-text-muted)' }}>{p.ready ? <><span aria-hidden="true">✓ </span>Ready</> : 'Not Ready'}</span>
            </div>
          ))}
        </div>
      ) : (
        <LoadingSpinner />
      )}
      <div style={{ display: 'flex', gap: '12px', flexWrap: 'wrap' }}>
        <Button onClick={handleReady} disabled={isReady}>{isReady ? 'Ready' : 'I am ready'}</Button>
        <Button variant="danger" onClick={handleLeave}>Leave Game</Button>
      </div>
    </main>
  );
}
