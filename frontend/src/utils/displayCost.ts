const GENERIC_SYMBOL = /^\{(\d+)\}$/;

const ZERO_SYMBOL = '{0}';

/**
 * CR 107.4b: a cost for a player to read, with its generic mana in one
 * symbol. The server appends the generic mana of an optional cost after the
 * colored symbols, so {1}{U}{4} reads as {5}{U}. CR 601.2f: a cost reduced to
 * no generic mana arrives as {0}{R}, which reads as {R}. The payment still
 * follows the server's symbols one by one.
 */
export function displayCost(symbols: readonly string[]): string[] {
  const generic = symbols.flatMap((symbol) => GENERIC_SYMBOL.exec(symbol)?.[1] ?? []).map(Number);
  if (generic.length === 0) return [...symbols];
  const sum = generic.reduce((total, amount) => total + amount, 0);
  const first = symbols.findIndex((symbol) => GENERIC_SYMBOL.test(symbol));
  const hasOtherSymbols = generic.length < symbols.length;
  return symbols.flatMap((symbol, index) => {
    if (!GENERIC_SYMBOL.test(symbol)) return [symbol];
    if (index !== first) return [];
    const total = `{${sum}}`;
    return total === ZERO_SYMBOL && hasOtherSymbols ? [] : [total];
  });
}
