import { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import type { MtgApiClient } from '@/api/client';
import { forgetPlayerToken } from '@/api/playerTokens';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import type { PlayerInfo } from '@/types/models';
import { Button } from '@/components/shared';
import { startRematch, type RematchOutcome } from './rematch';

export const MATCH_CONTINUES_MESSAGE = 'The match goes on: the next game starts after sideboarding.';

type Notice = Extract<RematchOutcome, { kind: 'matchContinues' | 'failed' }>;

function noticeText(notice: Notice): string {
  return notice.kind === 'matchContinues' ? MATCH_CONTINUES_MESSAGE : `Rematch failed: ${notice.message}`;
}

interface RematchButtonProps {
  client?: MtgApiClient | null;
  players: PlayerInfo[];
}

/** One click to play the same opponent again with the same deck, from the result screen. */
export function RematchButton({ client, players }: RematchButtonProps) {
  const navigate = useNavigate();
  const resetGame = useGameStore((s) => s.reset);
  const lastSetup = useLobbyStore((s) => s.lastSetup);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);

  const handleRematch = async () => {
    const { gameId: finishedGameId, playerId } = useLobbyStore.getState();
    if (!client || !finishedGameId) return;
    const opponentNames = players.filter((p) => p.playerId !== playerId).map((p) => p.name);
    setBusy(true);
    setNotice(null);
    const outcome = await startRematch(client, finishedGameId, opponentNames);
    if (outcome.kind === 'created' || outcome.kind === 'joined') {
      if (playerId) forgetPlayerToken(finishedGameId, playerId);
      resetGame();
      navigate(`/game/${outcome.gameId}`);
      return;
    }
    setBusy(false);
    if (outcome.kind !== 'noDeck') setNotice(outcome);
  };

  return (
    <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: '6px' }}>
      <Button
        onClick={() => void handleRematch()}
        disabled={!lastSetup || !client || busy}
        loading={busy}
        title={lastSetup ? 'Play the same opponent again with the same deck' : 'No deck was recorded for this game'}
      >
        Rematch
      </Button>
      {notice && <span role="status" style={{ fontSize: '0.85rem' }}>{noticeText(notice)}</span>}
    </div>
  );
}
