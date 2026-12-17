import { useEffect, useRef, useState } from 'react';
import { useUiStore } from '@/stores/uiStore';
import { useGameActions } from '@/hooks/useGameActions';
import { useGameStore } from '@/stores/gameStore';
import { Button } from '@/components/shared';
import {
  MANA_BUTTON_STYLE,
  ManaAbilityLabel,
  SacrificeChoice,
  useSacrificeCandidates,
} from './ManaAbilityChoice';
import type { LegalAction } from '@/types/models';

const ABILITY_INDEX_ATTRIBUTE = 'data-ability-index';

interface PickerBodyProps {
  objectId: number;
  abilities: LegalAction[];
  permName: string;
  nameMap: Map<number, string>;
  close: () => void;
}

function PickerBody({ objectId, abilities, permName, nameMap, close }: PickerBodyProps) {
  const { activateManaAbility } = useGameActions();
  const candidatesOf = useSacrificeCandidates();
  const [choosingIndex, setChoosingIndex] = useState<number | null>(null);
  const rowRef = useRef<HTMLDivElement>(null);
  const [returnFocusTo, setReturnFocusTo] = useState<number | null>(null);

  // WCAG 2.4.3: the ability list comes back with focus on the ability the player had picked.
  useEffect(() => {
    if (returnFocusTo === null) return;
    rowRef.current
      ?.querySelector<HTMLButtonElement>(`[${ABILITY_INDEX_ATTRIBUTE}="${returnFocusTo}"]`)
      ?.focus();
    setReturnFocusTo(null);
  }, [returnFocusTo]);

  const activate = (abilityIndex: number, chosenPermanent: number | undefined) => {
    if (chosenPermanent === undefined) void activateManaAbility(objectId, abilityIndex);
    else void activateManaAbility(objectId, abilityIndex, chosenPermanent);
    close();
  };

  const choosing = abilities.find((a, i) => (a.abilityIndex ?? i) === choosingIndex);
  const choosingCandidates = choosing ? candidatesOf(choosing) : [];
  if (choosing && choosingIndex !== null && choosingCandidates.length > 1) {
    return (
      <SacrificeChoice
        sourceName={permName}
        candidates={choosingCandidates}
        onChoose={(chosen) => activate(choosingIndex, chosen)}
        onCancel={() => {
          setChoosingIndex(null);
          setReturnFocusTo(choosingIndex);
        }}
      />
    );
  }

  const fallbackName = nameMap.get(objectId);
  return (
    <>
      <span style={{ fontSize: '0.85rem', fontWeight: 600 }}>Tap {permName} for:</span>
      <div ref={rowRef} style={{ display: 'flex', gap: '4px', flexWrap: 'wrap', alignItems: 'center' }}>
        {abilities.map((a, i) => {
          const abilityIndex = a.abilityIndex ?? i;
          const candidates = candidatesOf(a);
          return (
            <Button
              key={abilityIndex}
              {...{ [ABILITY_INDEX_ATTRIBUTE]: abilityIndex }}
              variant="secondary"
              style={MANA_BUTTON_STYLE}
              aria-haspopup={candidates.length > 1 ? true : undefined}
              onClick={() => (candidates.length > 1
                ? setChoosingIndex(abilityIndex)
                : activate(abilityIndex, candidates[0]?.objectId))}
            >
              <ManaAbilityLabel
                ability={a}
                candidates={candidates}
                fallback={fallbackName ? `Tap ${fallbackName}` : `Ability ${abilityIndex + 1}`}
              />
            </Button>
          );
        })}
        <Button variant="secondary" style={MANA_BUTTON_STYLE} onClick={close}>
          Cancel
        </Button>
      </div>
    </>
  );
}

export function ManaAbilityPicker() {
  const picker = useUiStore((s) => s.manaAbilityPicker);
  const setManaAbilityPicker = useUiStore((s) => s.setManaAbilityPicker);
  const battlefield = useGameStore((s) => s.gameState?.battlefield);

  if (!picker) return null;

  const nameMap = new Map<number, string>();
  battlefield?.forEach((p) => nameMap.set(p.objectId, p.name));
  const permName = nameMap.get(picker.objectId) ?? `#${picker.objectId}`;
  const close = () => setManaAbilityPicker(null);

  return (
    <div
      role="group"
      aria-label={`Mana abilities of ${permName}`}
      onKeyDown={(event) => {
        if (event.key !== 'Escape') return;
        event.stopPropagation();
        close();
      }}
      style={{
      position: 'absolute', bottom: '60px', left: '50%', transform: 'translateX(-50%)',
      background: 'var(--color-surface)', border: '1px solid var(--color-gold)',
      borderRadius: 'var(--radius)', padding: '10px 14px', zIndex: 40,
      display: 'flex', flexDirection: 'column', gap: '6px', minWidth: '180px',
      boxShadow: '0 4px 20px rgba(0,0,0,0.5)',
    }}>
      <PickerBody
        key={picker.objectId}
        objectId={picker.objectId}
        abilities={picker.abilities}
        permName={permName}
        nameMap={nameMap}
        close={close}
      />
    </div>
  );
}
