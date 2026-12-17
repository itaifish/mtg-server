import type { GameStatus, GamePhase, AutoPassMode } from '@/types/enums';
import type { PlayerInfo } from '@/types/models';

interface PhaseIndicatorProps {
  currentStatus: GameStatus;
  currentPhase?: GamePhase;
  landsPlayedThisTurn?: number;
  onPassUntilPhase?: (phase: GamePhase) => void;
  autoPassMode?: AutoPassMode;
  autoPassStopAtPhase?: GamePhase | null;
  /** Phases the player stops at, set by shift-clicking a phase. */
  phaseStops?: GamePhase[];
  onTogglePhaseStop?: (phase: GamePhase) => void;
  players?: PlayerInfo[];
  playerId?: string;
  activePlayerId?: string;
  priorityPlayerId?: string;
  turnNumber?: number;
  /** Spells cast this turn by every player, as storm counts them. Hidden when unknown or zero. */
  spellsCastThisTurn?: number;
}

const SAVED_STOP_MARK = '■';
const PASS_TARGET_MARK = '»';
const STOP_KEY = 's';
const HIGHLIGHT_FILL = 'var(--color-highlight-fill, #2468d8)';
const ON_HIGHLIGHT = 'var(--color-on-highlight, #fff)';

const pregameLabels: Record<string, string> = {
  WAITING_FOR_PLAYERS: 'Waiting',
  CHOOSING_PLAY_ORDER: 'Play Order',
  MULLIGAN: 'Mulligan',
  FINISHED: 'Finished',
};

const phaseLabels: { key: GamePhase; label: string }[] = [
  { key: 'UNTAP', label: 'Untap' },
  { key: 'UPKEEP', label: 'Upkeep' },
  { key: 'DRAW', label: 'Draw' },
  { key: 'PRECOMBAT_MAIN', label: 'Main 1' },
  { key: 'BEGINNING_OF_COMBAT', label: 'Begin Combat' },
  { key: 'DECLARE_ATTACKERS', label: 'Attackers' },
  { key: 'DECLARE_BLOCKERS', label: 'Blockers' },
  { key: 'FIRST_STRIKE_DAMAGE', label: 'First Strike' },
  { key: 'COMBAT_DAMAGE', label: 'Damage' },
  { key: 'END_OF_COMBAT', label: 'End Combat' },
  { key: 'POSTCOMBAT_MAIN', label: 'Main 2' },
  { key: 'END_STEP', label: 'End Step' },
  { key: 'CLEANUP', label: 'Cleanup' },
];

function playerName(players: PlayerInfo[] | undefined, playerId: string | undefined): string | undefined {
  return players?.find((player) => player.playerId === playerId)?.name;
}

export function PhaseIndicator({
  currentStatus,
  currentPhase,
  landsPlayedThisTurn,
  onPassUntilPhase,
  autoPassMode,
  autoPassStopAtPhase,
  phaseStops = [],
  onTogglePhaseStop,
  players,
  playerId,
  activePlayerId,
  priorityPlayerId,
  turnNumber,
  spellsCastThisTurn,
}: PhaseIndicatorProps) {
  if (currentStatus !== 'IN_PROGRESS') {
    const label = pregameLabels[currentStatus] ?? currentStatus;
    return (
      <div style={{ display: 'flex', gap: '4px', padding: '8px', background: 'var(--color-surface)', borderRadius: 'var(--radius)' }} role="group" aria-label={`Game status: ${label}`}>
        <span style={{ padding: '4px 10px', borderRadius: 'var(--radius)', fontSize: '0.8rem', fontWeight: 600, background: 'var(--color-gold)', color: 'var(--color-on-gold, var(--color-bg))' }}>
          {label}
        </span>
      </div>
    );
  }

  const isPassingUntilPhase = autoPassMode === 'UNTIL_PHASE' && autoPassStopAtPhase;
  const activeName = playerName(players, activePlayerId);
  const priorityName = playerName(players, priorityPlayerId);
  const turnLabel = activePlayerId === playerId
    ? 'Your turn'
    : activeName
      ? `${activeName}'s turn`
      : turnNumber != null
        ? `Turn ${turnNumber}`
        : undefined;
  const priorityLabel = priorityPlayerId === playerId
    ? 'You have priority'
    : priorityName
      ? `Waiting for ${priorityName}`
      : undefined;

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: '4px', minWidth: 0 }}>
      {(turnLabel || priorityLabel || turnNumber != null) && (
        <div style={{ display: 'flex', alignItems: 'center', gap: '8px', flexWrap: 'wrap', fontSize: '0.75rem' }}>
          {turnNumber != null && <span style={{ color: 'var(--color-text-muted)' }}>Turn {turnNumber}</span>}
          {turnLabel && <span style={{ fontWeight: 700 }}>{turnLabel}</span>}
          {priorityLabel && (
            <span style={{
              padding: '2px 8px',
              borderRadius: '999px',
              background: priorityPlayerId === playerId ? HIGHLIGHT_FILL : 'var(--color-bg-secondary)',
              color: priorityPlayerId === playerId ? ON_HIGHLIGHT : 'var(--color-text-muted)',
              border: '1px solid var(--color-border)',
              fontWeight: 600,
            }}>
              {priorityLabel}
            </span>
          )}
        </div>
      )}
      <div style={{ display: 'flex', alignItems: 'center', gap: '8px', flexWrap: 'wrap' }}>
        <div
          style={{ display: 'flex', gap: '2px', padding: '4px', background: 'var(--color-surface)', borderRadius: 'var(--radius)', flexWrap: 'wrap' }}
          role="group"
          aria-label={`Phases. Current phase: ${phaseLabels.find((phase) => phase.key === currentPhase)?.label ?? 'unknown'}`}
        >
          {phaseLabels.map((phase) => {
            const active = phase.key === currentPhase;
            const isStop = isPassingUntilPhase && phase.key === autoPassStopAtPhase;
            const isSavedStop = phaseStops.includes(phase.key);
            return (
              <button
                key={phase.key}
                type="button"
                title={`${isStop ? 'Passing' : 'Pass'} until ${phase.label}. Shift-click or press S to ${isSavedStop ? 'remove' : 'add'} a stop.`}
                aria-current={active ? 'step' : undefined}
                aria-pressed={isSavedStop}
                aria-keyshortcuts={onTogglePhaseStop ? 'S' : undefined}
                onKeyDown={(event) => {
                  if (event.key.toLowerCase() !== STOP_KEY || event.altKey || event.ctrlKey || event.metaKey || !onTogglePhaseStop) return;
                  event.preventDefault();
                  onTogglePhaseStop(phase.key);
                }}
                onClick={(event) => {
                  if (event.shiftKey && onTogglePhaseStop) {
                    onTogglePhaseStop(phase.key);
                    return;
                  }
                  onPassUntilPhase?.(phase.key);
                }}
                style={{
                  padding: '4px 7px',
                  borderRadius: 'var(--radius)',
                  fontSize: '0.7rem',
                  fontWeight: active ? 700 : 500,
                  background: active ? 'var(--color-gold)' : 'transparent',
                  color: active ? 'var(--color-on-gold, var(--color-bg))' : 'var(--color-text-muted)',
                  cursor: onPassUntilPhase ? 'pointer' : 'default',
                  boxShadow: isStop ? '0 0 0 2px var(--color-danger)' : isSavedStop ? '0 0 0 2px var(--color-accent, #3388ff)' : undefined,
                  outlineOffset: '1px',
                  border: 'none',
                }}
              >
                {isStop && <span aria-hidden="true">{PASS_TARGET_MARK} </span>}
                {isSavedStop && <span aria-hidden="true">{SAVED_STOP_MARK} </span>}
                {phase.label}
              </button>
            );
          })}
        </div>
        {landsPlayedThisTurn != null && (
          <span style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }} title="Lands played this turn">
            Lands played: {landsPlayedThisTurn} of 1
          </span>
        )}
        {spellsCastThisTurn != null && spellsCastThisTurn > 0 && (
          <span
            style={{ fontSize: '0.8rem', color: 'var(--color-text-muted)' }}
            title="Spells cast this turn by all players. Storm copies a spell once for each of them."
          >
            Spells this turn: {spellsCastThisTurn}
          </span>
        )}
      </div>
    </div>
  );
}