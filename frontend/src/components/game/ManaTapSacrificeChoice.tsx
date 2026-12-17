import { SacrificeChoice } from './ManaAbilityChoice';
import type { PendingManaSacrifice } from './useManaAbilityTap';

interface ManaTapSacrificeChoiceProps {
  pending: PendingManaSacrifice | null;
}

/** Asks which permanent a mana ability tapped from the battlefield sacrifices. */
export function ManaTapSacrificeChoice({ pending }: ManaTapSacrificeChoiceProps) {
  if (!pending) return null;
  return (
    <div
      style={{
        position: 'absolute', bottom: '60px', left: '50%', transform: 'translateX(-50%)',
        background: 'var(--color-surface)', border: '1px solid var(--color-gold)',
        borderRadius: 'var(--radius)', padding: '10px 14px', zIndex: 40,
        minWidth: '180px', boxShadow: '0 4px 20px rgba(0,0,0,0.5)',
      }}
    >
      <SacrificeChoice
        sourceName={pending.sourceName}
        candidates={pending.candidates}
        onChoose={pending.choose}
        onCancel={pending.cancel}
      />
    </div>
  );
}
