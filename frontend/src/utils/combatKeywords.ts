/**
 * The keywords that change how a block turns out, in the words printed on
 * cards, keyed by the name the server sends: CR 702.2 deathtouch, 702.4
 * double strike, 702.7 first strike, 702.9 flying, 702.15 lifelink, 702.17
 * reach, 702.19 trample, 702.111 menace.
 */
const COMBAT_KEYWORDS = {
  FirstStrike: 'first strike',
  DoubleStrike: 'double strike',
  Deathtouch: 'deathtouch',
  Lifelink: 'lifelink',
  Trample: 'trample',
  Flying: 'flying',
  Reach: 'reach',
  Menace: 'menace',
} as const satisfies Record<string, string>;

type CombatKeyword = keyof typeof COMBAT_KEYWORDS;

function isCombatKeyword(keyword: string): keyword is CombatKeyword {
  return keyword in COMBAT_KEYWORDS;
}

/** The combat keywords of a creature as printed words, in the order the server lists them. */
export function combatKeywordWords(keywords: readonly string[] | undefined): string[] {
  return (keywords ?? []).filter(isCombatKeyword).map((keyword) => COMBAT_KEYWORDS[keyword]);
}
