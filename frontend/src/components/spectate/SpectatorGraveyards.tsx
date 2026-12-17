import type { PlayerInfo } from '@/types/models';
import type { PlayerZoneEntry } from '@/types/api';

interface SpectatorGraveyardsProps {
  players: PlayerInfo[];
  graveyards: PlayerZoneEntry[];
}

const EMPTY_GRAVEYARD = 'Empty';

/** Every player's graveyard as a list of card names, newest last. */
export function SpectatorGraveyards({ players, graveyards }: SpectatorGraveyardsProps) {
  return (
    <section aria-label="Graveyards" style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
      {players.map((player) => {
        const cards = graveyards.find((entry) => entry.playerId === player.playerId)?.cards ?? [];
        return (
          <div key={player.playerId} className="panel" style={{ padding: '8px 10px', background: 'var(--color-surface)', borderRadius: 'var(--radius)' }}>
            <h2 style={{ margin: '0 0 4px', fontSize: '0.8rem' }}>{`${player.name}'s graveyard (${cards.length})`}</h2>
            {cards.length === 0 ? (
              <p style={{ margin: 0, fontSize: '0.75rem', color: 'var(--color-text-muted)' }}>{EMPTY_GRAVEYARD}</p>
            ) : (
              <ol aria-label={`${player.name}'s graveyard`} style={{ margin: 0, paddingLeft: '18px', fontSize: '0.75rem' }}>
                {cards.map((card) => <li key={card.objectId}>{card.name}</li>)}
              </ol>
            )}
          </div>
        );
      })}
    </section>
  );
}
