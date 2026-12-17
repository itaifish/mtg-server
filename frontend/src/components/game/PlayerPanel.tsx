import type { PlayerInfo } from '@/types/models';
import { useUiStore } from '@/stores/uiStore';
import type { SpellTarget } from '@/types/actions';
import { isOpenTarget, isTargetSelected, showsLegalTargets, toggleTarget } from './targeting';

export const LEGAL_TARGET_LABEL = 'Legal target';

interface PlayerPanelProps {
  player: PlayerInfo;
  isActive: boolean;
  graveyardSize?: number;
  onShowGraveyard?: () => void;
}

export function PlayerPanel({ player, isActive, graveyardSize, onShowGraveyard }: PlayerPanelProps) {
  const targetingMode = useUiStore((s) => s.targetingMode);
  const addTarget = useUiStore((s) => s.addTarget);
  const removeTarget = useUiStore((s) => s.removeTarget);

  const target: SpellTarget = { player: { playerId: player.playerId } };
  const selected = targetingMode ? isTargetSelected(targetingMode.selectedTargets, target) : false;

  const open = isOpenTarget(targetingMode, target);
  const marksLegal = showsLegalTargets(targetingMode) && open;
  const clickable = selected || open;

  const toggleTargeted = () => toggleTarget(targetingMode, target, addTarget, removeTarget);

  return (
    <div
      onClick={toggleTargeted}
      className="panel player-panel"
      role="group"
      aria-label={`${player.name}${isActive ? ', active player' : ''}${selected ? ', targeted' : ''}${marksLegal ? ', legal target' : ''}`}
      style={{
        padding: '8px 12px',
        background: 'var(--color-surface)',
        borderRadius: 'var(--radius)',
        border: isActive ? '2px solid var(--color-gold)' : 'var(--border-width) var(--border-style) var(--color-border)',
        boxShadow: selected
          ? '0 0 0 2px var(--color-accent, #3388ff)'
          : marksLegal ? '0 0 0 2px var(--color-gold)' : undefined,
        cursor: clickable ? 'pointer' : targetingMode ? 'not-allowed' : 'default',
        minWidth: '150px',
      }}
    >
      {selected && <div style={{ fontSize: '0.7rem', fontWeight: 700 }}>Targeted</div>}
      {marksLegal && <div style={{ fontSize: '0.7rem', fontWeight: 700 }}>{LEGAL_TARGET_LABEL}</div>}
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: '12px' }}>
        <span style={{ fontWeight: 600 }}>
          {isActive && <span aria-hidden="true" title="Active player">▶ </span>}
          {player.name}
        </span>
        <span
          role="img"
          aria-label={`Life total: ${player.lifeTotal}`}
          title="Life total"
          style={{ fontSize: '1.5rem', fontWeight: 700, color: 'var(--color-gold-text, var(--color-gold))', display: 'inline-flex', alignItems: 'center', gap: '4px' }}
        >
          <span aria-hidden="true" style={{ fontSize: '1rem' }}>♥</span>
          {player.lifeTotal}
        </span>
      </div>
      <div style={{ display: 'flex', gap: '12px', marginTop: '6px', fontSize: '0.8rem', color: 'var(--color-text-muted)', alignItems: 'center' }}>
        <span title="Cards in hand">Hand {player.handSize}</span>
        <span title="Cards in library">Library {player.librarySize}</span>
        {player.energy > 0 && <span title="Energy counters" style={{ color: 'var(--color-gold-text, var(--color-gold))' }}>Energy {player.energy}</span>}
        {onShowGraveyard && (
          <button
            type="button"
            title="Show the cards in this graveyard"
            onClick={(event) => { event.stopPropagation(); onShowGraveyard(); }}
            style={{ background: 'none', border: '1px solid var(--color-border)', borderRadius: 'var(--radius)', color: 'inherit', cursor: 'pointer', fontSize: 'inherit', padding: '2px 6px' }}
          >
            Graveyard {graveyardSize ?? 0}
          </button>
        )}
        {player.poisonCounters > 0 && (
          <span title="Poison counters" style={{ color: 'var(--color-danger-text, var(--color-danger))' }}><span aria-hidden="true">☠ </span>Poison {player.poisonCounters}</span>
        )}
      </div>
    </div>
  );
}