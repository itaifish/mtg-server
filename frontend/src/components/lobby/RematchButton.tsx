import { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import type { MtgApiClient } from '@/api/client';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { Button } from '@/components/shared';
import { startRematch, type RematchOutcome } from './rematch';

export const MATCH_CONTINUES_MESSAGE = 'The match goes on: the next game starts after sideboarding.';

type Notice = Extract<RematchOutcome, { kind: 'matchContinues' | 'failed' }>;

function noticeText(notice: Notice): string {
  return notice.kind === 'matchContinues' ? MATCH_CONTINUES_MESSAGE : `Rematch failed: ${notice.message}`;
}

interface RematchButtonProps {
  client?: MtgApiClient | null;
}

/** One click to play the same opponent again with the same deck, from the result screen. */
export function RematchButton({ client }: RematchButtonProps) {
  const navigate = useNavigate();
  const resetGame = useGameStore((s) => s.reset);
  const lastSetup = useLobbyStore((s) => s.lastSetup);
  const notice = useLobbyStore((s) => (s.rematchNotice?.gameId === s.gameId ? s.rematchNotice : null));
  const [busy, setBusy] = useState(false);

  const handleRematch = async () => {
    const { gameId: finishedGameId, setRematchNotice, setRematchPendingFor } = useLobbyStore.getState();
    if (!client || !finishedGameId) return;
    setBusy(true);
    setRematchNotice(null);
    setRematchPendingFor(finishedGameId);
    try {
      const outcome = await startRematch(client, finishedGameId);
      if (outcome.kind === 'created' || outcome.kind === 'joined') {
        // The token of the finished game stays: while this player waits alone
        // in the rematch lobby, each lobby poll asks the server with it whether
        // the opponent offered another lobby first.
        resetGame();
        // A new lobby waits for both players to say they are ready. The lobby
        // page shows that room and moves into the game when it starts.
        navigate('/');
        return;
      }
      setBusy(false);
      if (outcome.kind !== 'noDeck') setRematchNotice({ gameId: finishedGameId, text: noticeText(outcome) });
    } finally {
      setRematchPendingFor(null);
    }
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
      {notice && <span role="status" style={{ fontSize: '0.85rem' }}>{notice.text}</span>}
    </div>
  );
}
