import { ABILITY_DESCRIPTION_SEPARATOR, abilityLabel } from '@/utils/abilityLabel';

interface ResolvingSourceLineProps {
  name: string;
  abilityText?: string;
}

/** Names the card whose spell or ability asks the question. */
export function ResolvingSourceLine({ name, abilityText }: ResolvingSourceLineProps) {
  return (
    <p style={{ margin: '0 0 6px', fontSize: '0.8rem', color: 'var(--color-text-muted)', lineHeight: 1.4 }}>
      From <span style={{ fontWeight: 600, color: 'var(--color-gold-text, var(--color-gold))' }}>{name}</span>
      {abilityText ? `${ABILITY_DESCRIPTION_SEPARATOR}${abilityLabel(abilityText)}` : ''}
    </p>
  );
}
