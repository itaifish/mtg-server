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

  return (
    <div
      onClick={() => entry.objectId != null && selectObject(entry.objectId)}
      style={{
        display: 'flex', alignItems: 'flex-start', gap: '8px',
        marginBottom: index < total - 1 ? '4px' : 0,
        borderRadius: '4px', padding: '6px',
        border: '1px solid var(--color-border)',
        background: 'var(--color-bg-secondary)',
        cursor: 'pointer',
      }}
    >
      {imageUrl ? (
        <img src={imageUrl} alt={entry.name} style={{ width: '50px', borderRadius: '3px', flexShrink: 0 }} />
      ) : (
        <div style={{ width: '50px', height: '70px', borderRadius: '3px', background: 'var(--color-surface)', flexShrink: 0 }} />
      )}
      <div style={{ fontSize: '0.72rem', lineHeight: 1.35, minWidth: 0 }}>
        <div style={{ fontWeight: 700 }}>{entry.name}</div>
        <div style={{ color: 'var(--color-text-muted)', marginTop: '2px' }}>
          {kind} · {controller?.name ?? 'Unknown player'}
        </div>
        {abilityText && (
          <div style={{ color: 'var(--color-text)', marginTop: '3px', fontStyle: 'italic' }}>
            {abilityText}
          </div>
        )}
        {targetNames.length > 0 && (
          <div style={{ color: 'var(--color-gold)', marginTop: '3px' }}>
            Targets: {targetNames.join(', ')}
          </div>
        )}
      </div>
    </div>
  );
}