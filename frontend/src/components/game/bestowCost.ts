/**
 * CR 702.103a: the mana symbols of a bestow cost at the start of an oracle
 * line, such as "Bestow {3}{W}" or "Bestow\u2014{R}, Collect evidence 6.".
 * The legal action gives only the cost of the card cast as a creature, so
 * the overlay reads the bestow cost from the card text.
 */
const BESTOW_COST_LINE = /^Bestow(?:\s|\u2014)*((?:\{[^}]+\})+)/m;
const MANA_SYMBOL = /\{[^}]+\}/g;

/** The bestow mana cost in CR 107.4 symbols, or undefined when the text has none. */
export function bestowCostOf(oracleText: string): string[] | undefined {
  const symbols = BESTOW_COST_LINE.exec(oracleText)?.[1];
  return symbols?.match(MANA_SYMBOL) ?? undefined;
}
