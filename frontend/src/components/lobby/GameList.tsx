import type { GameSummary } from '@/stores/lobbyStore';
import { Link } from 'react-router-dom';
import { Button } from '@/components/shared';
import { watchPath } from '@/components/spectate/watchLink';
import { gameStatusLabel, seatsLabel } from '@/utils/gameStatusLabels';

interface GameListProps {
  games: GameSummary[];
  onJoin: (gameId: string) => void;
}

const rowStyle: React.CSSProperties = {
  display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: '8px', flexWrap: 'wrap',
  padding: '12px', background: 'var(--color-surface)', borderRadius: 'var(--radius)',
};

export function GameList({ games, onJoin }: GameListProps) {
  if (games.length === 0) {
    return <p style={{ color: 'var(--color-text-muted)' }}>No open games. Create one on the left, then ask your opponent to join it here.</p>;
  }
  return (
    <div className="panel" style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
      {games.map((g) => (
        <div key={g.gameId} className="card" style={rowStyle}>
          <div>
            <span style={{ fontWeight: 600 }}>{g.name}</span>
            <span style={{ color: 'var(--color-text-muted)', marginLeft: '12px', fontSize: '0.85rem' }}>{seatsLabel(g.playerCount)} · {gameStatusLabel(g.status)}</span>
          </div>
          <div style={{ display: 'flex', gap: '8px', alignItems: 'center' }}>
            <Link to={watchPath(g.gameId)} aria-label={`Watch ${g.name}`}>Watch</Link>
            {g.status === 'WAITING_FOR_PLAYERS' && (
              <Button variant="secondary" onClick={() => onJoin(g.gameId)} aria-label={`Join ${g.name}`}>Join</Button>
            )}
          </div>
        </div>
      ))}
    </div>
  );
}
