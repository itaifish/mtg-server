import type { ManaPoolInfo } from '@/types/models';
import { slotTotal } from '@/utils/manaPayment';

export const EMPTY_POOL: ManaPoolInfo = {
  white: { unrestricted: 0 },
  blue: { unrestricted: 0 },
  black: { unrestricted: 0 },
  red: { unrestricted: 0 },
  green: { unrestricted: 0 },
  colorless: { unrestricted: 0 },
};

const MANA_DISPLAY: { key: keyof ManaPoolInfo; symbol: string; name: string; color: string; light?: boolean }[] = [
  { key: 'white', symbol: 'W', name: 'white', color: '#f9faf4', light: true },
  { key: 'blue', symbol: 'U', name: 'blue', color: '#0e68ab' },
  { key: 'black', symbol: 'B', name: 'black', color: '#150b00' },
  { key: 'red', symbol: 'R', name: 'red', color: '#d3202a' },
  { key: 'green', symbol: 'G', name: 'green', color: '#00733e' },
  { key: 'colorless', symbol: 'C', name: 'colorless', color: '#ccc2c0', light: true },
];

const PIP_SIZE_PX = 26;
const COMPACT_PIP_SIZE_PX = 20;
const SINGLE = 1;

interface ManaPoolDisplayProps {
  pool: ManaPoolInfo;
  compact?: boolean;
}

/**
 * The mana in a pool, one pip per color.
 *
 * WCAG 1.4.1 and 1.1.1: each pip shows the letter of its color, with the
 * amount beside it, and the pool has a text name, so the color of a pip is
 * never the only way to tell which mana it is.
 */
export function ManaPoolDisplay({ pool, compact }: ManaPoolDisplayProps) {
  const entries = MANA_DISPLAY
    .map((entry) => ({ ...entry, amount: slotTotal(pool[entry.key]) }))
    .filter(({ amount }) => amount > 0);

  if (entries.length === 0) {
    return <span style={{ color: 'var(--color-text-muted)', fontSize: compact ? '0.7rem' : '0.8rem' }}>No mana</span>;
  }

  const size = compact ? COMPACT_PIP_SIZE_PX : PIP_SIZE_PX;
  const fontSize = compact ? '0.65rem' : '0.75rem';

  return (
    <div
      role="img"
      aria-label={`Mana pool: ${entries.map(({ amount, name }) => `${amount} ${name}`).join(', ')}`}
      style={{ display: 'flex', gap: '4px', alignItems: 'center' }}
    >
      {entries.map(({ key, symbol, color, light, amount }) => (
        <span key={key} style={{ display: 'inline-flex', alignItems: 'center', gap: '2px', fontSize, fontWeight: 700 }}>
          <span style={{
            display: 'flex', alignItems: 'center', justifyContent: 'center',
            background: color, color: light ? '#000' : '#fff',
            borderRadius: '50%', width: size, height: size,
            border: '1px solid rgba(255,255,255,0.3)',
          }}>
            {symbol}
          </span>
          {amount > SINGLE && <span>{amount}</span>}
        </span>
      ))}
    </div>
  );
}
