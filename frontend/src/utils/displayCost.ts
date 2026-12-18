const GENERIC_SYMBOL = /^\{(\d+)\}$/;

/**
 * CR 107.4b: a cost for a player to read, with its generic mana in one
 * symbol. The server appends the generic mana of an optional cost after the
 * colored symbols, so {1}{U}{4} reads as {5}{U}. The payment still follows
 * the server's symbols one by one.
 */
export function displayCost(symbols: readonly string[]): string[] {
  const generic = symbols.flatMap((symbol) => GENERIC_SYMBOL.exec(symbol)?.[1] ?? []).map(Number);
  if (generic.length <= 1) return [...symbols];
  const total = `{${generic.reduce((sum, amount) => sum + amount, 0)}}`;
  const first = symbols.findIndex((symbol) => GENERIC_SYMBOL.test(symbol));
  return symbols.flatMap((symbol, index) => {
    if (index === first) return [total];
    return GENERIC_SYMBOL.test(symbol) ? [] : [symbol];
  });
}
