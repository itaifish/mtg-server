import { useCallback, useEffect, useMemo, useState } from 'react';
import { useParams } from 'react-router-dom';
import { useApiClient } from '@/api/hooks';
import { useGameStore, selectHasPriority, GAME_POLL_INTERVAL_MS } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus, LegalActionType } from '@/types/enums';
import { LoadingSpinner } from '@/components/shared';
import { GameBoard } from '@/components/game3d';
import { PlayerPanel } from './PlayerPanel';
import { PhaseIndicator } from './PhaseIndicator';
import { ActionBar } from './ActionBar';
import { GameOverOverlay } from './GameOverOverlay';
import { CardPreview, CardHoverPreview } from './CardPreview';
import { PriorityIndicator } from './PriorityIndicator';
import { PregamePanel } from './PregamePanel';
import { CombatPanel } from './CombatPanel';
import { ChoicePanel } from './ChoicePanel';
import { ManaPanel } from './ManaPanel';
import { CastingOverlay } from './CastingOverlay';
import { StackOverlay } from './StackOverlay';
import { GraveyardOverlay } from './GraveyardOverlay';
import { TargetArrows } from './TargetArrows';
import { ManaPoolDisplay, EMPTY_POOL } from './ManaPoolDisplay';
import { ManaAbilityPicker } from './ManaAbilityPicker';
import { WaitingForOpponent } from './WaitingForOpponent';
import { ErrorToasts } from './ErrorToasts';
import { GameInteractionProvider } from './GameInteractionContext';
import { useGameHotkeys } from './useGameHotkeys';
import { useUiStore } from '@/stores/uiStore';
import { useGameActions } from '@/hooks/useGameActions';
import type { ActionInput } from '@/types/actions';
import type { GamePhase } from '@/types/enums';

export function GamePage() {
  const { gameId } = useParams<{ gameId: string }>();
  const client = useApiClient();
  const playerId = useLobbyStore((s) => s.playerId);
  const {
    gameState,
    legalActions,
    isSubmitting,
    error,
    clearError,
    startPolling,
    stopPolling,
  } = useGameStore();
  const hasPriority = useGameStore((s) => selectHasPriority(s, playerId ?? ''));
  const autoPassMode = useUiStore((s) => s.autoPassMode);
  const autoPassStopAtPhase = useUiStore((s) => s.autoPassStopAtPhase);
  const gameActions = useGameActions();
  const [dismissedMessage, setDismissedMessage] = useState<string | null>(null);

  useEffect(() => {
    if (!gameId || !playerId) return;
    startPolling(client, gameId, playerId, GAME_POLL_INTERVAL_MS);
    return () => stopPolling();
  }, [client, gameId, playerId, startPolling, stopPolling]);

  const manaAbilities = useMemo(
    () => legalActions.filter(
      (action) => action.actionType === LegalActionType.ACTIVATE_MANA_ABILITY && action.objectId != null,
    ),
    [legalActions],
  );

  useEffect(() => {
    useUiStore.getState().setManaAbilityIds(new Set(manaAbilities.map((action) => action.objectId!)));
    return () => useUiStore.getState().setManaAbilityIds(new Set());
  }, [manaAbilities]);

  const handleManaTap = useCallback((objectId: number) => {
    const abilities = manaAbilities.filter((action) => action.objectId === objectId);
    if (abilities.length === 1) {
      void gameActions.activateManaAbility(objectId, abilities[0].abilityIndex ?? 0);
    } else if (abilities.length > 1) {
      useUiStore.getState().setManaAbilityPicker({ objectId, abilities });
    }
  }, [manaAbilities, gameActions]);

  const handleAction = (action: ActionInput) => {
    if ('passPriority' in action) void gameActions.passPriority();
    else if ('playLand' in action) void gameActions.playLand(action.playLand.objectId);
    else if ('castSpell' in action) void gameActions.castSpell(action.castSpell.objectId, action.castSpell.manaPayment, action.castSpell.targets);
    else if ('activateManaAbility' in action) void gameActions.activateManaAbility(action.activateManaAbility.objectId, action.activateManaAbility.abilityIndex);
    else if ('declareAttackers' in action) void gameActions.declareAttackers(action.declareAttackers.attackers);
    else if ('declareBlockers' in action) void gameActions.declareBlockers(action.declareBlockers.blockers);
    else if ('chooseFirstPlayer' in action) void gameActions.chooseFirstPlayer(action.chooseFirstPlayer.firstPlayerId);
    else if ('keepHand' in action) void gameActions.keepHand(action.keepHand.cardsToBottom);
    else if ('mulligan' in action) void gameActions.mulligan();
    else if ('concede' in action) void gameActions.concede();
    else if ('makeChoice' in action && 'yesNo' in action.makeChoice) void gameActions.makeChoice(action.makeChoice.yesNo.value);
  };

  const handlePassPriority = useCallback(() => {
    void gameActions.passPriority();
  }, [gameActions]);

  const handlePassUntilPhase = (phase: GamePhase) => {
    useUiStore.getState().setAutoPassMode('UNTIL_PHASE', phase);
    void gameActions.setAutoPass('UNTIL_PHASE', phase);
  };

  const canPassPriority = legalActions.some(
    (action) => action.actionType === LegalActionType.PASS_PRIORITY,
  );
  useGameHotkeys({ canPassPriority, hasPriority, onPassPriority: handlePassPriority });

  const toastMessage = error ?? gameActions.error;
  useEffect(() => {
    setDismissedMessage(null);
  }, [toastMessage]);
  const visibleToast = toastMessage && toastMessage !== dismissedMessage ? toastMessage : null;
  const handleDismissToast = useCallback(() => {
    clearError();
    setDismissedMessage(toastMessage);
  }, [clearError, toastMessage]);

  if (!gameState) {
    return (
      <div style={{ display: 'flex', justifyContent: 'center', padding: '48px' }}>
        <LoadingSpinner />
      </div>
    );
  }

  const isPregame = gameState.status === GameStatus.CHOOSING_PLAY_ORDER || gameState.status === GameStatus.MULLIGAN;
  const hasCombat = legalActions.some(
    (action) => action.actionType === LegalActionType.DECLARE_ATTACKERS
      || action.actionType === LegalActionType.DECLARE_BLOCKERS,
  );
  const isInGame = gameState.status === GameStatus.IN_PROGRESS;

  return (
    <GameInteractionProvider tapMana={handleManaTap}>
      <div className="game-page" style={{ position: 'relative', height: '100%', display: 'flex', flexDirection: 'column' }}>
        <ErrorToasts
          message={visibleToast}
          onDismiss={handleDismissToast}
        />

        <div style={{ display: 'flex', flexDirection: 'column', gap: '4px', padding: '4px 8px', flexShrink: 0 }}>
          <div style={{ display: 'flex', justifyContent: 'space-between', gap: '8px', alignItems: 'center', flexWrap: 'wrap' }}>
            <div style={{ display: 'flex', gap: '8px', flex: 1, flexWrap: 'wrap' }}>
              {gameState.players.filter((player) => player.playerId !== playerId).map((player) => (
                <PlayerPanel key={player.playerId} player={player} isActive={gameState.activePlayerId === player.playerId} />
              ))}
            </div>
            <PriorityIndicator />
            <button
              onClick={useUiStore.getState().toggleSettings}
              style={{
                background: 'none', border: 'none', cursor: 'pointer', fontSize: '1.2rem',
                padding: '8px', color: 'var(--color-text-muted)', minWidth: '40px', minHeight: '40px',
              }}
              aria-label="Settings"
            >
              ⚙
            </button>
          </div>
          <PhaseIndicator
            currentStatus={gameState.status}
            currentPhase={gameState.phase}
            landsPlayedThisTurn={gameState.landsPlayedThisTurn}
            onPassUntilPhase={handlePassUntilPhase}
            autoPassMode={autoPassMode}
            autoPassStopAtPhase={autoPassStopAtPhase}
            players={gameState.players}
            playerId={playerId ?? undefined}
            activePlayerId={gameState.activePlayerId}
            priorityPlayerId={gameState.priorityPlayerId}
            turnNumber={gameState.turnNumber}
          />
        </div>

        <WaitingForOpponent />

        {isPregame && (
          <div style={{ padding: '0 8px 4px' }}>
            <PregamePanel />
          </div>
        )}

        <div style={{ flex: 1, minHeight: 0 }}>
          <GameBoard />
        </div>

        <div style={{ display: 'flex', gap: '6px', padding: '4px 8px', alignItems: 'center', flexShrink: 0, flexWrap: 'wrap' }}>
          {gameState.players.filter((player) => player.playerId === playerId).map((player) => (
            <PlayerPanel key={player.playerId} player={player} isActive={gameState.activePlayerId === player.playerId} />
          ))}
          {hasCombat && <CombatPanel />}
          <ChoicePanel />
          {isInGame && <ManaPanel />}
          {isInGame && (() => {
            const me = gameState.players.find((player) => player.playerId === playerId);
            const pool = me?.manaPool ?? EMPTY_POOL;
            return <ManaPoolDisplay pool={pool} compact />;
          })()}
          <div style={{ marginLeft: 'auto', flexShrink: 0 }}>
            <ActionBar
              legalActions={legalActions}
              isMyTurn={hasPriority}
              isSubmitting={isSubmitting}
              onAction={handleAction}
              gameStatus={gameState.status}
            />
          </div>
        </div>

        <CardPreview />
        <CardHoverPreview />
        <CastingOverlay />
        <ManaAbilityPicker />
        <StackOverlay />
        <TargetArrows />
        <GraveyardOverlay />
        {gameState.status === GameStatus.FINISHED && <GameOverOverlay players={gameState.players} />}
      </div>
    </GameInteractionProvider>
  );
}