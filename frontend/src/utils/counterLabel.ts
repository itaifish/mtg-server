import type { CounterInfo, CounterKind } from '@/types/api';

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

const CHOICE_INTROS = {
  CHOSEN_COLOR: 'Chosen color: ',
  CHOSEN_NAME: 'Chosen name: ',
  CHOSEN_NUMBER: 'Chosen number: ',
} as const satisfies Partial<Record<CounterKind, string>>;

const HIDDEN_KINDS: ReadonlySet<CounterKind> = new Set(['LINKED_CARD']);
const POWER_TOUGHNESS_COUNTER_KIND: CounterKind = 'POWER_TOUGHNESS';
const LOYALTY_COUNTER_KIND: CounterKind = 'LOYALTY';
const LOYALTY_COUNTER_TYPE = 'Loyalty';
const LOYALTY_LABEL = 'loyalty';

function signed(value: number): string {
  return value < 0 ? `${value}` : `+${value}`;
}

/**
 * The label of `count` counters from the internal `counterType` form, such as
 * `PowerToughness(PtModifier { power: -1, toughness: -1 })`, for a server that
 * sends no `kind`. Undefined for a counter that means nothing to the player.
 */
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

function isChoiceKind(kind: CounterKind): kind is keyof typeof CHOICE_INTROS {
  return kind in CHOICE_INTROS;
}

/** The label of a counter, from `kind` and `label` when the server sends them. */
export function counterInfoLabel(counter: CounterInfo): string | undefined {
  const { kind, label, count } = counter;
  if (kind === undefined || label === undefined) return counterLabel(counter.counterType, count);
  if (HIDDEN_KINDS.has(kind)) return undefined;
  if (isChoiceKind(kind)) return `${CHOICE_INTROS[kind]}${label}`;
  if (kind === POWER_TOUGHNESS_COUNTER_KIND && counter.powerDelta !== undefined && counter.toughnessDelta !== undefined) {
    return `${signed(counter.powerDelta * count)}/${signed(counter.toughnessDelta * count)}`;
  }
  return `${label} x${count}`;
}

/** The labels of the counters a player needs to read, in order. */
export function counterLabels(counters: readonly CounterInfo[] | undefined): string[] {
  return (counters ?? []).flatMap((counter) => counterInfoLabel(counter) ?? []);
}

/** CR 122.1a: whether the counter changes power and toughness. */
export function isPowerToughnessCounter(counter: CounterInfo): boolean {
  return counter.kind === undefined ? counter.counterType.startsWith(POWER_TOUGHNESS_KIND) : counter.kind === POWER_TOUGHNESS_COUNTER_KIND;
}

function isLoyaltyCounter(counter: CounterInfo): boolean {
  return counter.kind === undefined ? counter.counterType === LOYALTY_COUNTER_TYPE : counter.kind === LOYALTY_COUNTER_KIND;
}

/** The counters other than loyalty counters, for a view that prints the loyalty by itself. */
export function countersBesidesLoyalty(counters: readonly CounterInfo[] | undefined): CounterInfo[] {
  return (counters ?? []).filter((counter) => !isLoyaltyCounter(counter));
}

/**
 * CR 306.5b: a planeswalker's loyalty is the number of loyalty counters on
 * it, so the loyalty the server sends replaces the loyalty counter entry.
 */
export function countersWithLoyalty(counters: readonly CounterInfo[] | undefined, loyalty: number | undefined): CounterInfo[] {
  if (loyalty === undefined) return [...(counters ?? [])];
  return [
    ...countersBesidesLoyalty(counters),
    { counterType: LOYALTY_COUNTER_TYPE, kind: LOYALTY_COUNTER_KIND, label: LOYALTY_LABEL, count: loyalty },
  ];
}
