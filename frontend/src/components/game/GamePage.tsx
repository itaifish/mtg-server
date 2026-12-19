import { useCallback, useEffect, useLayoutEffect, useMemo, useState } from 'react';
import { Link, useParams } from 'react-router-dom';
import { useApiClient } from '@/api/hooks';
import { useGameStore, selectGameLog, selectHasPriority, GAME_POLL_INTERVAL_MS } from '@/stores/gameStore';
import { useLobbyStore } from '@/stores/lobbyStore';
import { GameStatus, LegalActionType, MatchStatus } from '@/types/enums';
import { LoadingSpinner } from '@/components/shared';
import { GameBoard } from '@/components/game3d';
import { PlayerPanel } from './PlayerPanel';
import { PhaseIndicator } from './PhaseIndicator';
import { ActionBar } from './ActionBar';
import { GameOverOverlay } from './GameOverOverlay';
import { CardPreview, CardHoverPreview } from './CardPreview';
import { PriorityIndicator } from './PriorityIndicator';
import { PregamePanel } from './PregamePanel';
import { ManaPanel } from './ManaPanel';
import { CastingOverlay } from './CastingOverlay';
import { StackOverlay } from './StackOverlay';
import { ZoneOverlay } from './ZoneOverlay';
import { ExileButton } from './ExileButton';
import { TargetArrows } from './TargetArrows';
import { ManaPoolDisplay, EMPTY_POOL } from './ManaPoolDisplay';
import { ManaAbilityPicker } from './ManaAbilityPicker';
import { ManaTapSacrificeChoice } from './ManaTapSacrificeChoice';
import { useManaAbilityTap } from './useManaAbilityTap';
import { WaitingForOpponent } from './WaitingForOpponent';
import { ErrorToasts } from './ErrorToasts';
import { GameLogPanel } from './GameLogPanel';
import { TurnGuide } from './TurnGuide';
import { TableSummary } from './TableSummary';
import { PendingDecisionDialog } from './decision/DecisionDialog';
import { GameInteractionProvider } from './GameInteractionContext';
import { useGameHotkeys } from './useGameHotkeys';
import { useIdleAutoPass } from './useIdleAutoPass';
import { GameClock } from './clock';
import { useUiStore } from '@/stores/uiStore';
import { useGameActions } from '@/hooks/useGameActions';
import { GAME_CONTROLS_HEIGHT_VAR, useHeightVariable } from '@/hooks/useHeightVariable';
import { useFocusFallback } from '@/hooks/useFocusFallback';
import { watchPath } from '@/components/spectate/watchLink';
import { MatchPanel } from '@/components/match';
import { nextStopPhase } from '@/utils/phaseStops';
import { spellsCastThisTurn } from '@/utils/spellsCastThisTurn';
import type { ActionInput } from '@/types/actions';
import type { MatchView } from '@/types/api';
import type { GamePhase } from '@/types/enums';

export const REMATCH_STARTING_MESSAGE = 'Starting the rematch...';
const GAME_PAGE_HEADING = 'Game';

/** Whether this page saw a rematch start for the game in its route. */
interface RematchSeen {
  gameId: string | undefined;
  started: boolean;
}

export function GamePage() {
  const { gameId } = useParams<{ gameId: string }>();
  const client = useApiClient();
  const playerId = useLobbyStore((s) => s.playerId);
  const lobbyGameId = useLobbyStore((s) => s.gameId);
  const restoreSeat = useLobbyStore((s) => s.restoreSeat);
  const rematchPendingFor = useLobbyStore((s) => s.rematchPendingFor);
  const {
    gameState,
    legalActions,
    isSubmitting,
    startPolling,
    stopPolling,
  } = useGameStore();
  const gameLog = useGameStore(selectGameLog);
  const controlsRef = useHeightVariable<HTMLDivElement>(GAME_CONTROLS_HEIGHT_VAR);
  const hasPriority = useGameStore((s) => selectHasPriority(s, playerId ?? ''));
  const autoPassMode = useUiStore((s) => s.autoPassMode);
  const autoPassStopAtPhase = useUiStore((s) => s.autoPassStopAtPhase);
  const phaseStops = useUiStore((s) => s.phaseStops);
  const togglePhaseStop = useUiStore((s) => s.togglePhaseStop);
  const gameActions = useGameActions();
  const [match, setMatch] = useState<MatchView | null>(null);
  const [rematchSeen, setRematchSeen] = useState<RematchSeen>({ gameId, started: false });
  const [page, setPage] = useState<HTMLElement | null>(null);
  useFocusFallback(page);

  // A reload empties the lobby store. The browser still holds the player
  // token, so the seat in the route's game is taken back from it.
  useLayoutEffect(() => {
    if (!gameId) return;
    if (playerId && lobbyGameId === gameId) return;
    // A rematch or a join may have moved the store to another game while
    // this page still shows the old route. Restoring the old seat would
    // point the new lobby at the game being left.
    if (playerId && lobbyGameId && lobbyGameId !== gameId) return;
    restoreSeat(gameId);
  }, [gameId, playerId, lobbyGameId, restoreSeat]);

  const seatedHere = Boolean(gameId) && playerId !== null && lobbyGameId === gameId;
  const rematchPendingHere = gameId !== undefined && rematchPendingFor === gameId;
  // A rematch moves the lobby store to the new lobby before the route leaves
  // the finished game, and the spinner covers that time. RematchButton
  // clears `rematchPendingFor` right after it navigates, and BrowserRouter
  // applies a navigation as a React transition, so this page renders once
  // more with no rematch pending. `rematchSeen` keeps the spinner up for
  // that render. A page opened with browser Back on the finished game saw no
  // rematch start, and shows the links out.
  const sawRematchStart = rematchSeen.gameId === gameId && rematchSeen.started;
  const rematchStarted = rematchPendingHere || (sawRematchStart && !seatedHere);
  if (rematchSeen.gameId !== gameId || rematchSeen.started !== rematchStarted) {
    setRematchSeen({ gameId, started: rematchStarted });
  }
  const rematchStarting = rematchStarted && !seatedHere;

  useEffect(() => {
    if (!gameId || !playerId || !seatedHere) return;
    startPolling(client, gameId, playerId, GAME_POLL_INTERVAL_MS);
    return () => stopPolling();
  }, [client, gameId, playerId, seatedHere, startPolling, stopPolling]);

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

  const manaTap = useManaAbilityTap(manaAbilities);

  const handleAction = (action: ActionInput) => {
    if ('passPriority' in action) void gameActions.passPriority();
    else if ('playLand' in action) void gameActions.playLand(action.playLand.objectId);
    else if ('castSpell' in action) void gameActions.castSpell(action.castSpell.objectId, action.castSpell.manaPayment, action.castSpell.targets);
    else if ('activateManaAbility' in action) manaTap.activate(action.activateManaAbility.objectId, action.activateManaAbility.abilityIndex, action.activateManaAbility.chosenPermanent);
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

  const nextStop = nextStopPhase(gameState?.phase, phaseStops);
  const handlePassToNextStop = () => {
    if (!nextStop) return;
    handlePassUntilPhase(nextStop);
  };

  const canPassPriority = legalActions.some(
    (action) => action.actionType === LegalActionType.PASS_PRIORITY,
  );
  useGameHotkeys({ canPassPriority, hasPriority, onPassPriority: handlePassPriority });
  useIdleAutoPass({ hasPriority });

  if (rematchStarting) {
    return (
      <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: '12px', padding: '48px' }}>
        <LoadingSpinner />
        <p style={{ margin: 0 }}>{REMATCH_STARTING_MESSAGE}</p>
      </div>
    );
  }

  if (!gameId || !playerId || !seatedHere) {
    return (
      <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: '12px', padding: '48px' }}>
        <p style={{ margin: 0 }}>This tab has no seat in game {gameId}.</p>
        {gameId && <Link to={watchPath(gameId)}>Watch this game</Link>}
        <Link to="/">Return to the lobby to resume a saved game</Link>
      </div>
    );
  }

  if (!gameState) {
    return (
      <div style={{ display: 'flex', justifyContent: 'center', padding: '48px' }}>
        <LoadingSpinner />
      </div>
    );
  }

  const isPregame = gameState.status === GameStatus.CHOOSING_PLAY_ORDER || gameState.status === GameStatus.MULLIGAN;
  const isInGame = gameState.status === GameStatus.IN_PROGRESS;
  const hasOpeningHandAction = legalActions.some(
    (action) => action.actionType === LegalActionType.REVEAL_OPENING_HAND,
  );
  const graveyardSize = (ownerId: string) =>
    gameState.graveyards?.find((entry) => entry.playerId === ownerId)?.cards.length ?? 0;

  return (
    <GameInteractionProvider tapMana={manaTap.tapPermanent}>
      <main ref={setPage} tabIndex={-1} className="game-page" style={{ position: 'relative', height: '100%', display: 'flex', flexDirection: 'column' }}>
        {/* WCAG 2.4.6: the page has a heading for a screen reader to land on. The table fills the screen, so it shows none. */}
        <h1 className="sr-only">{GAME_PAGE_HEADING}</h1>
        <ErrorToasts />
        <MatchPanel gameId={gameId} playerId={playerId} onMatch={setMatch} />

        <div style={{ display: 'flex', flexDirection: 'column', gap: '4px', padding: '4px 8px', flexShrink: 0 }}>
          <div style={{ display: 'flex', justifyContent: 'space-between', gap: '8px', alignItems: 'center', flexWrap: 'wrap' }}>
            <div style={{ display: 'flex', gap: '8px', flex: 1, flexWrap: 'wrap' }}>
              {gameState.players.filter((player) => player.playerId !== playerId).map((player) => (
                <PlayerPanel key={player.playerId} player={player} isActive={gameState.activePlayerId === player.playerId} graveyardSize={graveyardSize(player.playerId)} onShowGraveyard={() => useUiStore.getState().setViewingZone('opponentGraveyard')} />
              ))}
            </div>
            <ExileButton />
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
          {gameState.clock && <GameClock clock={gameState.clock} players={gameState.players} />}
          <PhaseIndicator
            currentStatus={gameState.status}
            currentPhase={gameState.phase}
            landsPlayedThisTurn={gameState.landsPlayedThisTurn}
            onPassUntilPhase={handlePassUntilPhase}
            autoPassMode={autoPassMode}
            autoPassStopAtPhase={autoPassStopAtPhase}
            phaseStops={phaseStops}
            onTogglePhaseStop={togglePhaseStop}
            players={gameState.players}
            playerId={playerId ?? undefined}
            activePlayerId={gameState.activePlayerId}
            priorityPlayerId={gameState.priorityPlayerId}
            turnNumber={gameState.turnNumber}
            spellsCastThisTurn={spellsCastThisTurn(gameLog, gameState.players.map((player) => player.name))}
          />
          {isInGame && <TurnGuide />}
        </div>

        <WaitingForOpponent />

        {(isPregame || hasOpeningHandAction) && (
          <div style={{ padding: '0 8px 4px' }}>
            <PregamePanel />
          </div>
        )}

        <div className="game-board-area" style={{ flex: 1, minHeight: 0, display: 'flex' }}>
          <div className="game-board" style={{ flex: 1, minWidth: 0, position: 'relative' }}>
            <GameBoard />
            <StackOverlay />
            <TableSummary />
          </div>
          <GameLogPanel />
        </div>

        <div ref={controlsRef} className="game-controls" style={{ display: 'flex', gap: '6px', padding: '4px 8px', alignItems: 'center', flexShrink: 0, flexWrap: 'wrap' }}>
          {gameState.players.filter((player) => player.playerId === playerId).map((player) => (
            <PlayerPanel key={player.playerId} player={player} isActive={gameState.activePlayerId === player.playerId} graveyardSize={graveyardSize(player.playerId)} onShowGraveyard={() => useUiStore.getState().setViewingZone('myGraveyard')} />
          ))}
          {isInGame && <ManaPanel />}
          {isInGame && (() => {
            const me = gameState.players.find((player) => player.playerId === playerId);
            const pool = me?.manaPool ?? EMPTY_POOL;
            return <ManaPoolDisplay pool={pool} compact />;
          })()}
          <div className="action-bar-slot" style={{ marginLeft: 'auto' }}>
            <ActionBar
              legalActions={legalActions}
              isMyTurn={hasPriority}
              isSubmitting={isSubmitting}
              onAction={handleAction}
              gameStatus={gameState.status}
              nextStopPhase={nextStop}
              onPassToNextStop={handlePassToNextStop}
              inMatch={match !== null}
            />
          </div>
        </div>

        <CardPreview />
        <CardHoverPreview />
        <CastingOverlay />
        <ManaAbilityPicker />
        <ManaTapSacrificeChoice pending={manaTap.pendingSacrifice} />
        <TargetArrows />
        <ZoneOverlay />
        {/* CR 104.1: a game that is over asks nothing more, even when the state still carries a question. */}
        {gameState.status !== GameStatus.FINISHED && <PendingDecisionDialog />}
        {gameState.status === GameStatus.FINISHED && match?.status !== MatchStatus.SIDEBOARDING && (
          <GameOverOverlay players={gameState.players} client={client} clock={gameState.clock} match={match} />
        )}
      </main>
    </GameInteractionProvider>
  );
}
