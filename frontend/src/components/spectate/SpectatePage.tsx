import { useEffect } from 'react';
import { Link, useParams } from 'react-router-dom';
import { useApiClient } from '@/api/hooks';
import { GAME_POLL_INTERVAL_MS, useGameStore } from '@/stores/gameStore';
import { GameStatus } from '@/types/enums';
import { gameStatusLabel } from '@/utils/gameStatusLabels';
import { PHASE_NAMES } from '@/utils/turnHint';
import { LoadingSpinner } from '@/components/shared';
import { GameClock } from '@/components/game/clock';
import { GameBoard } from '@/components/game3d';
import { PlayerPanel } from '@/components/game/PlayerPanel';
import { GameLogPanel } from '@/components/game/GameLogPanel';
import { StackOverlay } from '@/components/game/StackOverlay';
import { TableSummary } from '@/components/game/TableSummary';
import { CardPreview, CardHoverPreview } from '@/components/game/CardPreview';
import { SpectatorMatchScore } from '@/components/match';
import { SpectatorGraveyards } from './SpectatorGraveyards';

export const SPECTATING_LABEL = 'Spectating';
export const SPECTATE_PAGE_HEADING = 'Watching a game';
export const SPECTATOR_BOARD_LABEL = 'Game table, shown from the seat of the first player. Table as text lists its cards.';

const badgeStyle: React.CSSProperties = {
  padding: '2px 10px',
  borderRadius: '999px',
  background: 'var(--color-accent, #3388ff)',
  color: 'var(--color-bg, #000)',
  fontWeight: 700,
  fontSize: '0.8rem',
};

/** The public view of a game for a viewer with no seat: no hands, no decisions, no actions. */
export function SpectatePage() {
  const { gameId } = useParams<{ gameId: string }>();
  const client = useApiClient();
  const gameState = useGameStore((s) => s.gameState);
  const error = useGameStore((s) => s.error);
  const startSpectating = useGameStore((s) => s.startSpectating);

  useEffect(() => {
    if (!gameId) return;
    useGameStore.getState().reset();
    startSpectating(client, gameId, GAME_POLL_INTERVAL_MS);
    return () => useGameStore.getState().reset();
  }, [client, gameId, startSpectating]);

  const watched = gameState && gameState.gameId === gameId ? gameState : null;

  if (!watched) {
    return (
      <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: '12px', padding: '48px' }}>
        <span role="status" style={badgeStyle}>{SPECTATING_LABEL}</span>
        {error ? <p style={{ margin: 0 }}>{`Could not load game ${gameId}: ${error}`}</p> : <LoadingSpinner />}
        <Link to="/">Return to the lobby</Link>
      </div>
    );
  }

  const activePlayer = watched.players.find((player) => player.playerId === watched.activePlayerId);
  const finished = watched.status === GameStatus.FINISHED;

  return (
    <main className="game-page spectate-page" style={{ position: 'relative', height: '100%', display: 'flex', flexDirection: 'column' }}>
      <h1 className="sr-only">{SPECTATE_PAGE_HEADING}</h1>
      <header style={{ display: 'flex', gap: '12px', alignItems: 'center', padding: '6px 8px', flexWrap: 'wrap' }}>
        <span role="status" style={badgeStyle}>{SPECTATING_LABEL}</span>
        <span>{gameStatusLabel(watched.status)}</span>
        <span>{`Turn ${watched.turnNumber}`}</span>
        {watched.phase && !finished && <span>{PHASE_NAMES[watched.phase]}</span>}
        {activePlayer && !finished && <span>{`${activePlayer.name}'s turn`}</span>}
        {gameId && <SpectatorMatchScore gameId={gameId} />}
        <Link to="/" style={{ marginLeft: 'auto' }}>Leave</Link>
      </header>
      <div style={{ display: 'flex', gap: '8px', padding: '0 8px 4px', flexWrap: 'wrap', alignItems: 'center' }}>
        {watched.players.map((player) => (
          <PlayerPanel key={player.playerId} player={player} isActive={watched.activePlayerId === player.playerId} />
        ))}
        {watched.clock && <GameClock clock={watched.clock} players={watched.players} />}
      </div>
      <div className="game-board-area" style={{ flex: 1, minHeight: 0, display: 'flex' }}>
        <div className="game-board" style={{ flex: 1, minWidth: 0, position: 'relative' }}>
          <GameBoard label={SPECTATOR_BOARD_LABEL} />
          <StackOverlay />
          <TableSummary />
        </div>
        <div style={{ width: '220px', flexShrink: 0, overflowY: 'auto', padding: '0 8px' }}>
          <SpectatorGraveyards players={watched.players} graveyards={watched.graveyards ?? []} />
        </div>
        <GameLogPanel />
      </div>
      <CardPreview />
      <CardHoverPreview />
    </main>
  );
}
