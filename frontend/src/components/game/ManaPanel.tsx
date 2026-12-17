import { useRef, useState } from 'react';
import { useGameStore } from '@/stores/gameStore';
import { useGameActions } from '@/hooks/useGameActions';
import { LegalActionType } from '@/types/enums';
import { Button } from '@/components/shared';
import {
  MANA_BUTTON_STYLE,
  ManaAbilityLabel,
  SacrificeChoice,
  useSacrificeCandidates,
} from './ManaAbilityChoice';
import type { LegalAction } from '@/types/models';

const ABILITY_KEY_ATTRIBUTE = 'data-mana-ability';

function abilityKey(action: LegalAction, index: number): string {
  return `${action.objectId}-${action.abilityIndex ?? index}`;
}

export function ManaPanel() {
  const legalActions = useGameStore((s) => s.legalActions);
  const battlefield = useGameStore((s) => s.gameState?.battlefield);
  const { activateManaAbility, isLoading } = useGameActions();
  const candidatesOf = useSacrificeCandidates();
  const [choosingKey, setChoosingKey] = useState<string | null>(null);
  const regionRef = useRef<HTMLDivElement>(null);

  const manaAbilities = legalActions.filter(
    (a) => a.actionType === LegalActionType.ACTIVATE_MANA_ABILITY && a.objectId !== undefined,
  );

  if (manaAbilities.length === 0) return null;

  const nameMap = new Map<number, string>();
  battlefield?.forEach((p) => nameMap.set(p.objectId, p.name));
  const nameOf = (a: LegalAction) => (a.objectId != null ? nameMap.get(a.objectId) : undefined);

  const activate = (a: LegalAction, chosenPermanent: number | undefined) => {
    setChoosingKey(null);
    const abilityIndex = a.abilityIndex ?? 0;
    if (chosenPermanent === undefined) void activateManaAbility(a.objectId!, abilityIndex);
    else void activateManaAbility(a.objectId!, abilityIndex, chosenPermanent);
  };

  // WCAG 2.4.3: closing the choice puts focus back on the button that opened it.
  const cancelChoice = (key: string) => {
    setChoosingKey(null);
    regionRef.current?.querySelector<HTMLButtonElement>(`[${ABILITY_KEY_ATTRIBUTE}="${key}"]`)?.focus();
  };

  const choosingIndex = manaAbilities.findIndex((a, i) => abilityKey(a, i) === choosingKey);
  const choosing = choosingIndex >= 0 ? manaAbilities[choosingIndex] : undefined;
  const choosingCandidates = choosing ? candidatesOf(choosing) : [];

  return (
    <div
      ref={regionRef}
      role="region"
      aria-label="Mana abilities"
      style={{ padding: '12px', background: 'var(--color-surface)', borderRadius: 'var(--radius)' }}
    >
      <h2 style={{ margin: '0 0 8px', fontSize: '0.85rem', color: 'var(--color-text-muted)' }}>
        Mana Abilities
      </h2>
      <div style={{ display: 'flex', gap: '4px', flexWrap: 'wrap' }}>
        {manaAbilities.map((a, i) => {
          const key = abilityKey(a, i);
          const candidates = candidatesOf(a);
          const name = nameOf(a);
          const asksWhich = candidates.length > 1;
          return (
            <Button
              key={key}
              {...{ [ABILITY_KEY_ATTRIBUTE]: key }}
              variant="secondary"
              disabled={isLoading}
              aria-expanded={asksWhich ? choosingKey === key : undefined}
              onClick={() => (asksWhich ? setChoosingKey(key) : activate(a, candidates[0]?.objectId))}
              style={MANA_BUTTON_STYLE}
            >
              <ManaAbilityLabel
                ability={a}
                name={name}
                candidates={candidates}
                fallback={name ? `Tap ${name}` : `Tap #${a.objectId}`}
              />
            </Button>
          );
        })}
      </div>
      {choosing && choosingKey && choosingCandidates.length > 1 && (
        <div style={{ marginTop: '8px' }}>
          <SacrificeChoice
            sourceName={nameOf(choosing) ?? `#${choosing.objectId}`}
            candidates={choosingCandidates}
            onChoose={(objectId) => activate(choosing, objectId)}
            onCancel={() => cancelChoice(choosingKey)}
          />
        </div>
      )}
    </div>
  );
}
