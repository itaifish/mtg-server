/**
 * The server describes an activated ability as "<costs>: <effect name>",
 * where the effect name is an internal identifier such as "SearchLibrary".
 * These names say nothing useful to a player, so they are left out.
 */
const UNHELPFUL_EFFECT_NAMES: ReadonlySet<string> = new Set([
  'Sequence', 'ForEach', 'Conditional', 'Choose', 'Custom', 'Extended',
  'SearchStep', 'LookStep', 'ActivateStep', 'ActivateChosen', 'FinishLook',
]);

export const ABILITY_DESCRIPTION_SEPARATOR = ': ';
const WORD_BOUNDARY = /(?<=[a-z])(?=[A-Z])/g;
/** A {0} cost, as in Lotus Bloom's suspend, reaches the client as an empty first cost: ", Exile this card: ...". */
const LEADING_EMPTY_COST = /^,\s*/;

function humanize(effectName: string): string {
  const words = effectName.split(WORD_BOUNDARY).map((word) => word.toLowerCase());
  const sentence = words.join(' ');
  return sentence.charAt(0).toUpperCase() + sentence.slice(1);
}

/** "{T}, Pay 1 life: SearchLibrary" becomes "{T}, Pay 1 life: Search library". */
export function abilityLabel(rawDescription: string): string {
  const description = rawDescription.replace(LEADING_EMPTY_COST, '');
  const split = description.lastIndexOf(ABILITY_DESCRIPTION_SEPARATOR);
  if (split < 0) return description;
  const costs = description.slice(0, split);
  const effect = description.slice(split + ABILITY_DESCRIPTION_SEPARATOR.length);
  if (!/^[A-Z][A-Za-z]*$/.test(effect)) return description;
  return UNHELPFUL_EFFECT_NAMES.has(effect) ? costs : `${costs}${ABILITY_DESCRIPTION_SEPARATOR}${humanize(effect)}`;
}
