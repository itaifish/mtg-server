import { useEffect } from 'react';
import { useNavigate } from 'react-router-dom';
import { useApiClient } from '@/api/hooks';
import { PLAYER_TOKEN_TTL_HOURS } from '@/api/playerTokens';
import { useLobbyStore } from '@/stores/lobbyStore';
import type { SavedGame } from '@/stores/lobbyStore';
import { GameStatus } from '@/types/enums';
import { gameStatusLabel } from '@/utils/gameStatusLabels';
import { Button, ErrorBanner } from '@/components/shared';

export const SAVED_GAMES_HELP =
  `Your seats are saved in this browser for ${PLAYER_TOKEN_TTL_HOURS} hours, so you can close the tab and resume the game later. `
  + 'On a shared computer, anyone who opens this browser can resume them. Press "Forget saved games" when you are done.';

const rowStyle: React.CSSProperties = {
  display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: '12px', flexWrap: 'wrap',
  padding: '12px', background: 'var(--color-surface)', borderRadius: 'var(--radius)',
};

function opponentsLabel(game: SavedGame): string {
  return game.opponentNames.length > 0 ? `vs ${game.opponentNames.join(', ')}` : 'waiting for an opponent';
}

/** The in-progress games this browser holds a seat in, each one click from the board. */
export function ResumeGames() {
  const client = useApiClient();
  const navigate = useNavigate();
  const savedGames = useLobbyStore((s) => s.savedGames);
  const notice = useLobbyStore((s) => s.notice);
  const loadSavedGames = useLobbyStore((s) => s.loadSavedGames);
  const resumeGame = useLobbyStore((s) => s.resumeGame);
  const forgetSavedGames = useLobbyStore((s) => s.forgetSavedGames);
  const clearNotice = useLobbyStore((s) => s.clearNotice);

  useEffect(() => {
    void loadSavedGames(client);
  }, [client, loadSavedGames]);

  const handleResume = async (game: SavedGame) => {
    const status = await resumeGame(client, game);
    if (status !== null && status !== GameStatus.WAITING_FOR_PLAYERS) navigate(`/game/${game.gameId}`);
  };

  return (
    <section aria-label="Resume game" className="panel" style={{ display: 'flex', flexDirection: 'column', gap: '8px' }}>
      <h2 className="heading-sm">Resume game</h2>
      {notice && <ErrorBanner message={notice} onDismiss={clearNotice} />}
      {savedGames.length === 0 ? (
        <p style={{ color: 'var(--color-text-muted)', margin: 0 }}>No saved games in this browser.</p>
      ) : (
        savedGames.map((game) => (
          <div key={`${game.gameId}/${game.playerId}`} className="card" style={rowStyle}>
            <div>
              <span style={{ fontWeight: 600 }}>{game.playerName}</span>
              <span style={{ color: 'var(--color-text-muted)', marginLeft: '12px', fontSize: '0.85rem' }}>
                {`${opponentsLabel(game)} · ${gameStatusLabel(game.status)} · turn ${game.turnNumber}`}
              </span>
            </div>
            <Button onClick={() => void handleResume(game)} aria-label={`Resume as ${game.playerName}`}>Resume</Button>
          </div>
        ))
      )}
      <p style={{ color: 'var(--color-text-muted)', fontSize: '0.8rem', margin: 0 }}>{SAVED_GAMES_HELP}</p>
      <div>
        <Button variant="secondary" onClick={forgetSavedGames}>Forget saved games</Button>
      </div>
    </section>
  );
}
