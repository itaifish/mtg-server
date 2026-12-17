/**
 * The words a player reads for a counter. The server sends the counter kind in
 * its debug form, such as `PowerToughness(PtModifier { power: -1, toughness: -1 })`
 * or `Named("color:Red")`, so this turns that form into plain text.
 */
const POWER_TOUGHNESS_KIND = 'PowerToughness';
const POWER_TOUGHNESS = /^PowerToughness\(PtModifier \{ power: (-?\d+), toughness: (-?\d+) \}\)$/;
const NAMED = /^Named\("(.*)"\)$/;
const WORD_BOUNDARY = /([a-z])([A-Z])/g;

/** Named counters that record a choice made for the permanent, with the words that introduce it. */
const CHOICE_PREFIXES = [
  ['color:', 'Chosen color: '],
  ['card-name:', 'Chosen name: '],
] as const;

/** Named counters that only link the permanent to a card it exiled, which the player never needs to read. */
const LINK_PREFIXES = ['Imprint:', 'ExiledWith:'] as const;

function signed(value: number): string {
  return value < 0 ? `${value}` : `+${value}`;
}

/** The label of `count` counters of `counterType`, or undefined for a counter that means nothing to the player. */
export function counterLabel(counterType: string, count: number): string | undefined {
  const modifier = POWER_TOUGHNESS.exec(counterType);
  if (modifier) {
    return `${signed(Number(modifier[1]) * count)}/${signed(Number(modifier[2]) * count)}`;
  }
  if (counterType === POWER_TOUGHNESS_KIND) return `${signed(count)}/${signed(count)}`;
  const named = NAMED.exec(counterType)?.[1];
  if (named !== undefined) {
    if (LINK_PREFIXES.some((prefix) => named.startsWith(prefix))) return undefined;
    const choice = CHOICE_PREFIXES.find(([prefix]) => named.startsWith(prefix));
    if (choice) return `${choice[1]}${named.slice(choice[0].length)}`;
    return `${named} x${count}`;
  }
  return `${counterType.replace(WORD_BOUNDARY, '$1 $2').toLowerCase()} x${count}`;
}
