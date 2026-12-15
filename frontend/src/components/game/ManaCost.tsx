import type { CSSProperties } from 'react';
import type { ManaPoolInfo } from '@/types/models';
import { slotTotal } from '@/utils/manaPayment';

const PRODUCED_MANA_SYMBOLS: { key: keyof ManaPoolInfo; symbol: string }[] = [
  { key: 'white', symbol: '{W}' },
  { key: 'blue', symbol: '{U}' },
  { key: 'black', symbol: '{B}' },
  { key: 'red', symbol: '{R}' },
  { key: 'green', symbol: '{G}' },
  { key: 'colorless', symbol: '{C}' },
];

/** The mana symbols a pool or ability provides, one entry per non-empty color. */
export function manaSymbolsForPool(pool: ManaPoolInfo): string[] {
  return PRODUCED_MANA_SYMBOLS
    .filter(({ key }) => slotTotal(pool[key]) > 0)
    .map(({ symbol }) => symbol);
}

const MANA_COLORS: Record<string, string> = {
  W: '#f8f6d8',
  U: '#0e68ab',
  B: '#2b2320',
  R: '#d3202a',
  G: '#00733e',
  C: '#b9b2ad',
};

const GENERIC_COLOR = '#6f6a66';
const DEFAULT_SYMBOL_SIZE = 20;
const NARROW_SYMBOL_SIZE = 16;
const TEXT_COLORS: Record<string, string> = {
  W: '#1d1b16',
  C: '#1d1b16',
  GENERIC: '#ffffff',
};

function colorFor(part: string): string {
  if (/^\d+$/.test(part) || part === 'X') return GENERIC_COLOR;
  return MANA_COLORS[part] ?? GENERIC_COLOR;
}

function textColorFor(part: string): string {
  if (/^\d+$/.test(part) || part === 'X') return TEXT_COLORS.GENERIC;
  return TEXT_COLORS[part] ?? '#ffffff';
}

function symbolBackground(parts: string[]): string {
  if (parts.length === 1) return colorFor(parts[0]);
  const first = colorFor(parts[0]);
  const second = colorFor(parts[1]);
  return `linear-gradient(135deg, ${first} 0 50%, ${second} 50% 100%)`;
}

interface ManaSymbolProps {
  symbol: string;
  size?: number;
}

/** One CR 107.4 mana symbol drawn with CSS, for example {1}, {R} or {W/U}. */
export function ManaSymbol({ symbol, size = DEFAULT_SYMBOL_SIZE }: ManaSymbolProps) {
  const inner = symbol.replace(/^\{|\}$/g, '');
  const parts = inner.split('/');
  const label = parts.join('/');
  const fontSize = label.length > 1 ? NARROW_SYMBOL_SIZE * 0.58 : size * 0.62;
  const style: CSSProperties = {
    display: 'inline-flex',
    alignItems: 'center',
    justifyContent: 'center',
    width: size,
    height: size,
    borderRadius: '50%',
    background: symbolBackground(parts),
    color: textColorFor(parts[0]),
    border: '1px solid rgba(255, 255, 255, 0.45)',
    boxShadow: '0 1px 2px rgba(0, 0, 0, 0.35)',
    fontSize,
    fontWeight: 800,
    lineHeight: 1,
    flexShrink: 0,
  };

  return (
    <span role="img" aria-label={`{${label}}`} title={`{${label}}`} style={style}>
      {label}
    </span>
  );
}

interface ManaCostProps {
  symbols?: string[];
  size?: number;
}

/** A server-provided mana cost such as ["{1}", "{R}"] rendered as mana symbols. */
export function ManaCost({ symbols, size = DEFAULT_SYMBOL_SIZE }: ManaCostProps) {
  if (!symbols || symbols.length === 0) return null;

  return (
    <span
      role="img"
      aria-label={`Mana cost: ${symbols.join(' ')}`}
      style={{ display: 'inline-flex', alignItems: 'center', gap: 3, flexWrap: 'wrap' }}
    >
      {symbols.map((symbol, index) => (
        <ManaSymbol key={`${symbol}-${index}`} symbol={symbol} size={size} />
      ))}
    </span>
  );
}