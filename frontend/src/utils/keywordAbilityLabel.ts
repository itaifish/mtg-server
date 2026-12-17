import { abilityLabel, ABILITY_DESCRIPTION_SEPARATOR } from './abilityLabel';

const COST_SEPARATOR = ', ';
/** A cost part made of mana symbols only, such as "{2}{B}{B}". Tap and untap symbols are not mana. */
const MANA_ONLY_COST = /^(\{(?![TQ]\})[^}]+\})+$/;

interface KeywordAbility {
  /** The cost part that marks the keyword ability. It is left out of the label. */
  marker: string;
  verb: string;
  /**
   * What the label adds about the effect, by effect name in lower case with
   * no spaces. The server sends either "DrawCards" or "Draw cards".
   */
  effects: Readonly<Record<string, string>>;
}

/**
 * CR 702.29a: cycling is "[cost], Discard this card: Draw a card", and a
 * typecycling ability searches instead. CR 702.62a: suspend exiles the card
 * from the hand with time counters.
 */
const KEYWORD_ABILITIES: readonly KeywordAbility[] = [
  { marker: 'Discard this card', verb: 'Cycle', effects: { drawcards: '', searchlibrary: ' to search your library' } },
  { marker: 'Exile this card', verb: 'Suspend', effects: { suspend: '' } },
];

function effectKey(effect: string): string {
  return effect.replace(/\s+/g, '').toLowerCase();
}

function splitDescription(description: string): { costs: string[]; effect: string } | undefined {
  const split = description.lastIndexOf(ABILITY_DESCRIPTION_SEPARATOR);
  if (split < 0) return undefined;
  return {
    costs: description.slice(0, split).split(COST_SEPARATOR),
    effect: description.slice(split + ABILITY_DESCRIPTION_SEPARATOR.length),
  };
}

/**
 * The button label of an activated ability. Cycling and suspend read as
 * "Cycle Street Wraith: Pay 2 life" and "Suspend Living End", because the
 * server's "Discard this card: Draw cards" does not name the keyword. When
 * the button shows the mana cost as symbols, the label leaves it out.
 */
export function activatedAbilityLabel(cardName: string, description: string, hasManaCost: boolean): string {
  const parts = splitDescription(description);
  const keyword = parts && KEYWORD_ABILITIES.find((ability) =>
    parts.costs.includes(ability.marker) && effectKey(parts.effect) in ability.effects);
  if (!parts || !keyword) return `Use ${cardName}: ${abilityLabel(description)}`;
  const otherCosts = parts.costs.filter((cost) =>
    cost !== keyword.marker && !(hasManaCost && MANA_ONLY_COST.test(cost)));
  const costText = otherCosts.length > 0 ? `${ABILITY_DESCRIPTION_SEPARATOR}${otherCosts.join(COST_SEPARATOR)}` : '';
  return `${keyword.verb} ${cardName}${keyword.effects[effectKey(parts.effect)]}${costText}`;
}
