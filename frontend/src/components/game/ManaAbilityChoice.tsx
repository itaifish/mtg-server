import { useCallback, useEffect, useRef } from 'react';
import { useGameStore } from '@/stores/gameStore';
import { useUiStore } from '@/stores/uiStore';
import { Button } from '@/components/shared';
import { ManaSymbol, manaSymbolsForPool } from './ManaCost';
import {
  manaAbilityCostText,
  sacrificeCandidateLabels,
  sacrificeCandidatesFor,
  sacrificeText,
  type SacrificeCandidate,
} from '@/utils/abilityManaSources';
import type { LegalAction } from '@/types/models';

const SYMBOL_SIZE = 16;
export const MANA_BUTTON_STYLE = { fontSize: '0.8rem', padding: '6px 12px' } as const;
const ESCAPE_KEY = 'Escape';

/**
 * Gives the permanents a mana ability may sacrifice now, with their names.
 * While a spell or ability is being paid for, its object is left out.
 */
export function useSacrificeCandidates(): (ability: LegalAction) => SacrificeCandidate[] {
  const battlefield = useGameStore((s) => s.gameState?.battlefield);
  const payingFor = useUiStore((s) => s.pendingCast?.objectId);
  return useCallback(
    (ability: LegalAction) => sacrificeCandidateLabels(sacrificeCandidatesFor(ability, payingFor, battlefield), battlefield),
    [battlefield, payingFor],
  );
}

interface ManaAbilityLabelProps {
  ability: LegalAction;
  name?: string;
  candidates: readonly SacrificeCandidate[];
  fallback: string;
}

/** What a mana ability adds and every cost it has, such as "Gilded Goose {G} {T}, Sacrifice Food". */
export function ManaAbilityLabel({ ability, name, candidates, fallback }: ManaAbilityLabelProps) {
  const symbols = ability.manaProduced ? manaSymbolsForPool(ability.manaProduced) : [];
  const costText = manaAbilityCostText(ability, candidates);
  if (symbols.length === 0 && !costText) return <>{ability.description ?? fallback}</>;
  return (
    <span style={{ display: 'inline-flex', alignItems: 'center', gap: '4px', flexWrap: 'wrap' }}>
      {name && <span>{name}</span>}
      {symbols.length > 0
        ? symbols.map((symbol) => <ManaSymbol key={symbol} symbol={symbol} size={SYMBOL_SIZE} />)
        : ability.description}
      {costText && <span style={{ color: 'var(--color-text-muted)' }}>{costText}</span>}
    </span>
  );
}

interface SacrificeChoiceProps {
  sourceName: string;
  candidates: readonly SacrificeCandidate[];
  onChoose: (objectId: number) => void;
  onCancel: () => void;
}

/** CR 602.2b, 601.2h: asks which permanent a mana ability sacrifices. */
export function SacrificeChoice({ sourceName, candidates, onChoose, onCancel }: SacrificeChoiceProps) {
  const groupRef = useRef<HTMLDivElement>(null);
  const prompt = `Sacrifice which permanent for ${sourceName}?`;

  // WCAG 2.4.3: focus moves into the choice the player just opened.
  useEffect(() => {
    groupRef.current?.querySelector<HTMLButtonElement>('button')?.focus();
  }, []);

  return (
    <div
      ref={groupRef}
      role="group"
      aria-label={prompt}
      onKeyDown={(event) => {
        if (event.key !== ESCAPE_KEY) return;
        event.stopPropagation();
        onCancel();
      }}
      style={{ display: 'flex', flexDirection: 'column', gap: '6px' }}
    >
      <span style={{ fontSize: '0.85rem', fontWeight: 600 }}>{prompt}</span>
      <div style={{ display: 'flex', gap: '4px', flexWrap: 'wrap', alignItems: 'center' }}>
        {candidates.map((candidate) => (
          <Button
            key={candidate.objectId}
            variant="secondary"
            style={MANA_BUTTON_STYLE}
            onClick={() => onChoose(candidate.objectId)}
          >
            {sacrificeText(candidate)}
          </Button>
        ))}
        <Button variant="secondary" style={MANA_BUTTON_STYLE} onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </div>
  );
}
