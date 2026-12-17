import { abilityLabel, ABILITY_DESCRIPTION_SEPARATOR } from './abilityLabel';

const COST_SEPARATOR = ', ';
/** A cost part made of mana symbols only, such as "{2}{B}{B}". Tap and untap symbols are not mana. */
const MANA_ONLY_COST = /^(\{(?![TQ]\})[^}]+\})+$/;

interface KeywordEffect {
  /** Matches the sentence the server writes for the effect of the ability. */
  sentence: RegExp;
  /** What the label adds about the effect. */
  note: string;
}

interface KeywordAbility {
  /** The cost part that marks the keyword ability. It is left out of the label. */
  marker: string;
  verb: string;
  effects: readonly KeywordEffect[];
}

/**
 * CR 702.29a: cycling is "[cost], Discard this card: Draw a card". CR 702.29e:
 * a typecycling ability searches for a card of the type instead. CR 702.62a:
 * suspend exiles the card from the hand with time counters.
 */
const KEYWORD_ABILITIES: readonly KeywordAbility[] = [
  {
    marker: 'Discard this card',
    verb: 'Cycle',
    effects: [
      { sentence: /^Draw a card$/, note: '' },
      {
        sentence: /^Search your library for an? [^,]+ card, reveal it, put it into your hand, then shuffle$/,
        note: ' to search your library',
      },
    ],
  },
  {
    marker: 'Exile this card',
    verb: 'Suspend',
    effects: [{ sentence: /^Suspend this card /, note: '' }],
  },
];

interface Description {
  costs: string[];
  effect: string;
}

function splitDescription(description: string): Description | undefined {
  const split = description.lastIndexOf(ABILITY_DESCRIPTION_SEPARATOR);
  if (split < 0) return undefined;
  return {
    costs: description.slice(0, split).split(COST_SEPARATOR).map((cost) => cost.trim()).filter((cost) => cost.length > 0),
    effect: description.slice(split + ABILITY_DESCRIPTION_SEPARATOR.length),
  };
}

function keywordOf({ costs, effect }: Description): { ability: KeywordAbility; note: string } | undefined {
  for (const ability of KEYWORD_ABILITIES) {
    if (!costs.includes(ability.marker)) continue;
    const match = ability.effects.find(({ sentence }) => sentence.test(effect));
    if (match) return { ability, note: match.note };
  }
  return undefined;
}

/**
 * The button label of an activated ability. Cycling and suspend read as
 * "Cycle Street Wraith: Pay 2 life" and "Suspend Living End", because the
 * server's "Discard this card: Draw a card" does not name the keyword. When
 * the button shows the mana cost as symbols, the label leaves it out.
 */
export function activatedAbilityLabel(cardName: string, description: string, hasManaCost: boolean): string {
  const parts = splitDescription(description);
  const keyword = parts && keywordOf(parts);
  if (!parts || !keyword) return `Use ${cardName}: ${abilityLabel(description)}`;
  const otherCosts = parts.costs.filter((cost) =>
    cost !== keyword.ability.marker && !(hasManaCost && MANA_ONLY_COST.test(cost)));
  const costText = otherCosts.length > 0 ? `${ABILITY_DESCRIPTION_SEPARATOR}${otherCosts.join(COST_SEPARATOR)}` : '';
  return `${keyword.ability.verb} ${cardName}${keyword.note}${costText}`;
}
