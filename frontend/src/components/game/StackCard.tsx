import { useCardImage } from '@/hooks/useCardImage';
import { abilityLabel } from '@/utils/abilityLabel';
import { useUiStore } from '@/stores/uiStore';
import { useGameStore } from '@/stores/gameStore';
import { targetLabel } from './targeting';
import type { StackEntryInfo } from '@/types/api';

interface StackCardProps {
  entry: StackEntryInfo;
  index: number;
  total: number;
}

export function StackCard({ entry, index, total }: StackCardProps) {
  const imageUrl = useCardImage(entry.oracleId);
  const selectObject = useUiStore((s) => s.selectObject);
  const gameState = useGameStore((s) => s.gameState);

  const controller = gameState?.players.find((player) => player.playerId === entry.controller);
  const kind = entry.abilityText ? 'Ability' : 'Spell';
  const abilityText = entry.abilityText ? abilityLabel(entry.abilityText) : undefined;
  const targetNames = (entry.targets ?? []).map((target) => targetLabel(target, gameState));

  // WCAG 2.1.1 and 4.1.2: the entry is a button, so the keyboard opens the card too, and its name is
  // the text on it (WCAG 2.5.3). Its inline clip-path and transform undo the cut the themes give every
  // button, which would clip the card image.
  return (
    <button
      type="button"
      disabled={entry.objectId == null}
      onClick={() => entry.objectId != null && selectObject(entry.objectId)}
      style={{
        display: 'flex', alignItems: 'flex-start', gap: '8px', width: '100%',
        marginBottom: index < total - 1 ? '4px' : 0,
        borderRadius: '4px', padding: '6px',
        border: '1px solid var(--color-border)',
        background: 'var(--color-bg-secondary)', color: 'var(--color-text)',
        cursor: 'pointer', textAlign: 'left', font: 'inherit',
        clipPath: 'none', transform: 'none', textTransform: 'none', letterSpacing: 'normal',
      }}
    >
      {imageUrl ? (
        <img src={imageUrl} alt="" style={{ width: '50px', borderRadius: '3px', flexShrink: 0 }} />
      ) : (
        <span style={{ display: 'block', width: '50px', height: '70px', borderRadius: '3px', background: 'var(--color-surface)', flexShrink: 0 }} />
      )}
      <span style={{ display: 'block', fontSize: '0.72rem', lineHeight: 1.35, minWidth: 0 }}>
        <span style={{ display: 'block', fontWeight: 700 }}>{entry.name}</span>
        <span style={{ display: 'block', color: 'var(--color-text-muted)', marginTop: '2px' }}>
          {kind} · {controller?.name ?? 'Unknown player'}
        </span>
        {abilityText && (
          <span style={{ display: 'block', color: 'var(--color-text)', marginTop: '3px', fontStyle: 'italic' }}>
            {abilityText}
          </span>
        )}
        {targetNames.length > 0 && (
          <span style={{ display: 'block', color: 'var(--color-gold-text, var(--color-gold))', marginTop: '3px' }}>
            Targets: {targetNames.join(', ')}
          </span>
        )}
      </span>
    </button>
  );
}