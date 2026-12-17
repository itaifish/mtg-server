import { useState } from 'react';
import { useGameStore } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { useGameActions } from '@/hooks/useGameActions';
import { GameStatus, LegalActionType } from '@/types/enums';
import { Button } from '@/components/shared';
import { MulliganHand } from './MulliganHand';

export function PregamePanel() {
  const gameState = useGameStore((s) => s.gameState);
  const legalActions = useGameStore((s) => s.legalActions);
  const playerId = useLobbyStore((s) => s.playerId);
  const { chooseFirstPlayer, keepHand, mulligan, revealOpeningHand, isLoading } = useGameActions();
  const [selectedCards, setSelectedCards] = useState<number[]>([]);

  if (!gameState) return null;

  if (gameState.status === GameStatus.CHOOSING_PLAY_ORDER) {
    const isChooser = gameState.playOrderChooserId === playerId;
    return (
      <div
        role="region"
        aria-label="Choose play order"
        style={{ padding: '16px', background: 'var(--color-surface)', borderRadius: 'var(--radius)' }}
      >
        <h2 style={{ margin: '0 0 12px', fontSize: '1rem' }}>Choose Who Goes First</h2>
        {isChooser ? (
          <div style={{ display: 'flex', gap: '8px', flexWrap: 'wrap' }}>
            {gameState.players.map((p) => (
              <Button
                key={p.playerId}
                variant="secondary"
                disabled={isLoading}
                loading={isLoading}
                onClick={() => chooseFirstPlayer(p.playerId)}
              >
                {p.playerId === playerId ? 'I go first' : `${p.name} goes first`}
              </Button>
            ))}
          </div>
        ) : (
          <p style={{ color: 'var(--color-text-muted)', margin: 0 }}>
            Waiting for opponent to choose…
          </p>
        )}
      </div>
    );
  }

  if (gameState.status === GameStatus.MULLIGAN) {
    const me = gameState.players.find((p) => p.playerId === playerId);
    const mulliganCount = me?.mulliganCount ?? 0;
    const hasKept = me?.hasKept ?? false;
    const hand = gameState.hand ?? [];
    const needToBottom = mulliganCount;
    const firstPlayer = gameState.players.find((p) => p.playerId === gameState.activePlayerId);
    const firstPlayerLine = !firstPlayer
      ? ''
      : firstPlayer.playerId === playerId ? 'You go first. ' : `${firstPlayer.name} goes first. `;

    const toggleCard = (objectId: number) => {
      setSelectedCards((prev) =>
        prev.includes(objectId) ? prev.filter((id) => id !== objectId) : prev.length < needToBottom ? [...prev, objectId] : prev,
      );
    };

    const handleKeep = () => {
      if (needToBottom > 0) {
        keepHand(selectedCards);
      } else {
        keepHand();
      }
      setSelectedCards([]);
    };

    const handleMulligan = () => {
      mulligan();
      setSelectedCards([]);
    };

    if (hasKept) {
      return (
        <div role="region" aria-label="Mulligan decision" style={{ padding: '16px', background: 'var(--color-surface)', borderRadius: 'var(--radius)' }}>
          <p style={{ color: 'var(--color-text-muted)', margin: 0, fontSize: '0.85rem' }}>
            Hand kept. Waiting for opponent…
          </p>
        </div>
      );
    }

    return (
      <div
        role="region"
        aria-label="Mulligan decision"
        style={{ padding: '16px', background: 'var(--color-surface)', borderRadius: 'var(--radius)' }}
      >
        <h2 style={{ margin: '0 0 8px', fontSize: '1rem' }}>Opening Hand</h2>
        <p style={{ margin: '0 0 8px', fontSize: '0.85rem', color: 'var(--color-text-muted)' }}>
          {firstPlayerLine}Keep this hand, or mulligan to shuffle it away and draw seven new cards. For each mulligan you put one card on the bottom of your library when you keep.
        </p>
        {mulliganCount > 0 && (
          <p style={{ color: 'var(--color-gold-text, var(--color-gold))', margin: '0 0 8px', fontSize: '0.85rem', fontWeight: 600 }}>
            Mulliganed {mulliganCount} time{mulliganCount > 1 ? 's' : ''}: select {needToBottom} card{needToBottom > 1 ? 's' : ''} to put on bottom
          </p>
        )}
        <MulliganHand
          cards={hand}
          selectedIds={selectedCards}
          selectable={needToBottom > 0}
          onToggle={toggleCard}
        />
        <div style={{ display: 'flex', gap: '8px' }}>
          <Button
            variant="primary"
            disabled={isLoading || (needToBottom > 0 && selectedCards.length !== needToBottom)}
            loading={isLoading}
            onClick={handleKeep}
          >
            Keep{needToBottom > 0 ? ` (${selectedCards.length}/${needToBottom} selected)` : ''}
          </Button>
          <Button variant="secondary" disabled={isLoading} loading={isLoading} onClick={handleMulligan}>
            Mulligan
          </Button>
        </div>
      </div>
    );
  }

  const openingHandActions = legalActions.filter(
    (action) => action.actionType === LegalActionType.REVEAL_OPENING_HAND && action.objectId !== undefined,
  );

  if (gameState.status === GameStatus.IN_PROGRESS && openingHandActions.length > 0) {
    return (
      <div
        role="region"
        aria-label="Opening hand"
        style={{ padding: '16px', background: 'var(--color-surface)', borderRadius: 'var(--radius)' }}
      >
        <h2 style={{ margin: '0 0 8px', fontSize: '1rem' }}>Opening Hand</h2>
        <p style={{ margin: '0 0 12px', fontSize: '0.85rem', color: 'var(--color-text-muted)' }}>
          Before the first turn, you may reveal a card from your opening hand or begin the game with it on the battlefield.
        </p>
        <div style={{ display: 'flex', gap: '8px', flexWrap: 'wrap' }}>
          {openingHandActions.map((action) => (
            <Button
              key={action.objectId}
              variant="primary"
              disabled={isLoading}
              loading={isLoading}
              onClick={() => revealOpeningHand(action.objectId!)}
            >
              {action.description ?? 'Reveal a card from your opening hand'}
            </Button>
          ))}
        </div>
      </div>
    );
  }

  return null;
}
