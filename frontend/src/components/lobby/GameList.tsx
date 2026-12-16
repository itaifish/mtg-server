import type { GameSummary } from '@/stores/lobbyStore';
import { Link } from 'react-router-dom';
import { Button } from '@/components/shared';
import { watchPath } from '@/components/spectate/watchLink';
import { gameStatusLabel, seatsLabel } from '@/utils/gameStatusLabels';
import { deckNameFor } from './deckNames';
import { formatLabel } from './gameListView';

interface GameListProps {
  games: GameSummary[];
  onJoin: (gameId: string) => void;
  /** A search or filter is set, so an empty list means nothing matched. */
  filtersActive?: boolean;
  onClearFilters?: () => void;
}

const rowStyle: React.CSSProperties = {
  display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: '8px', flexWrap: 'wrap',
  padding: '12px', background: 'var(--color-surface)', borderRadius: 'var(--radius)',
};

const mutedStyle: React.CSSProperties = { color: 'var(--color-text-muted)' };

function detailsLabel(game: GameSummary): string {
  const deckName = deckNameFor(game.gameId);
  const details = [formatLabel(game.format), seatsLabel(game.playerCount), gameStatusLabel(game.status)];
  return [...details, ...(deckName ? [`Your deck: ${deckName}`] : [])].join(' · ');
}

export function GameList({ games, onJoin, filtersActive = false, onClearFilters }: GameListProps) {
  if (games.length === 0) {
    if (filtersActive) {
      return (
        <div style={{ display: 'flex', gap: '8px', alignItems: 'center', flexWrap: 'wrap' }}>
          <p style={{ ...mutedStyle, margin: 0 }}>No games match the filters.</p>
          {onClearFilters && <Button variant="secondary" onClick={onClearFilters}>Clear filters</Button>}
        </div>
      );
    }
    return <p style={mutedStyle}>No open games. Create one on the left, then ask your opponent to join it here.</p>;
  }
  return (
    <div className="panel" style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
      {games.map((g) => (
        <div key={g.gameId} className="card" style={rowStyle}>
          <div>
            <span style={{ fontWeight: 600 }}>{g.name}</span>
            <span style={{ ...mutedStyle, marginLeft: '12px', fontSize: '0.85rem' }}>{detailsLabel(g)}</span>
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
