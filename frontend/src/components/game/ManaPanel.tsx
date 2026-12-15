import { useGameStore } from '@/stores/gameStore';
import { useGameActions } from '@/hooks/useGameActions';
import { LegalActionType } from '@/types/enums';
import { Button } from '@/components/shared';
import { ManaCost, manaSymbolsForPool } from './ManaCost';
import type { LegalAction } from '@/types/models';

function AbilityLabel({ action, name }: { action: LegalAction; name?: string }) {
  if (action.manaProduced) {
    const symbols = manaSymbolsForPool(action.manaProduced);
    if (symbols.length > 0) {
      return (
        <span style={{ display: 'inline-flex', alignItems: 'center', gap: '4px' }}>
          {name && <span>{name}</span>}
          <ManaCost symbols={symbols} size={16} />
        </span>
      );
    }
  }
  if (action.description) return <>{action.description}</>;
  return <>{name ? `Tap ${name}` : `Tap #${action.objectId}`}</>;
}

export function ManaPanel() {
  const legalActions = useGameStore((s) => s.legalActions);
  const battlefield = useGameStore((s) => s.gameState?.battlefield);
  const { activateManaAbility, isLoading } = useGameActions();

  const manaAbilities = legalActions.filter(
    (a) => a.actionType === LegalActionType.ACTIVATE_MANA_ABILITY && a.objectId !== undefined,
  );

  if (manaAbilities.length === 0) return null;

  const nameMap = new Map<number, string>();
  battlefield?.forEach((p) => nameMap.set(p.objectId, p.name));

  return (
    <div
      role="region"
      aria-label="Mana abilities"
      style={{ padding: '12px', background: 'var(--color-surface)', borderRadius: 'var(--radius)' }}
    >
      <h4 style={{ margin: '0 0 8px', fontSize: '0.85rem', color: 'var(--color-text-muted)' }}>
        Mana Abilities
      </h4>
      <div style={{ display: 'flex', gap: '4px', flexWrap: 'wrap' }}>
        {manaAbilities.map((a, i) => (
          <Button
            key={`${a.objectId}-${a.abilityIndex ?? i}`}
            variant="secondary"
            disabled={isLoading}
            onClick={() => activateManaAbility(a.objectId!, a.abilityIndex ?? 0)}
            style={{ fontSize: '0.8rem', padding: '6px 12px' }}
          >
            <AbilityLabel action={a} name={a.objectId != null ? nameMap.get(a.objectId) : undefined} />
          </Button>
        ))}
      </div>
    </div>
  );
}