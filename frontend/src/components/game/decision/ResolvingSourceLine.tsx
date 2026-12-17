import type { StackEntryInfo } from '@/types/api';
import { abilityLabel } from '@/utils/abilityLabel';

/** Names the spell or ability that asks the question, with its text when the server sent it. */
export function ResolvingSourceLine({ source }: { source: StackEntryInfo }) {
  return (
    <p style={{ margin: '0 0 6px', fontSize: '0.8rem', color: 'var(--color-text-muted)', lineHeight: 1.4 }}>
      From <span style={{ fontWeight: 600, color: 'var(--color-gold)' }}>{source.name}</span>
      {source.abilityText ? `: ${abilityLabel(source.abilityText)}` : ''}
    </p>
  );
}
