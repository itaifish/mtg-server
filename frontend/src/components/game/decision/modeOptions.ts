import type { DecisionModeOption } from '@/types/api';

/** One button of a mode decision. `indices` are the server options it stands for. */
export interface OptionRow {
  label: string;
  indices: number[];
}

const SINGLE_PICK = 1;

/**
 * The rows to show for a mode decision. When the player picks exactly one
 * option, options with the same label are the same choice (three Plains in a
 * library search), so they share a row. With more to pick, every option keeps
 * a row, because the player may want two of the same card.
 */
export function optionRows(options: readonly DecisionModeOption[], max: number): OptionRow[] {
  const rows: OptionRow[] = [];
  options.forEach((option, index) => {
    const same = max === SINGLE_PICK ? rows.find((row) => row.label === option.label) : undefined;
    if (same) same.indices.push(index);
    else rows.push({ label: option.label, indices: [index] });
  });
  return rows;
}

const MANA_SYMBOL = /\{[^{}]+\}/g;

export type LabelPart = { text: string } | { symbols: string[] };

/** Splits "Dash {1}{R}" into the text "Dash " and the symbols {1} and {R}. */
export function labelParts(label: string): LabelPart[] {
  const parts: LabelPart[] = [];
  let textStart = 0;
  for (const match of label.matchAll(MANA_SYMBOL)) {
    const start = match.index;
    const between = label.slice(textStart, start);
    const last = parts[parts.length - 1];
    if (between.trim() === '' && last && 'symbols' in last) {
      last.symbols.push(match[0]);
    } else {
      if (between !== '') parts.push({ text: between });
      parts.push({ symbols: [match[0]] });
    }
    textStart = start + match[0].length;
  }
  const rest = label.slice(textStart);
  if (rest !== '') parts.push({ text: rest });
  return parts;
}
