const SOURCE_SEPARATOR = ': ';
const NOT_FOUND = -1;

export const APPLIES_FIRST = 'Applies first';
export const APPLIES_LATER = 'Applies after it, if it still can';

export interface OrderedEffect {
  title: string;
  detail?: string;
}

function capitalized(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/**
 * CR 616.1: the server names an effect as "Deflecting Palm: prevent the
 * damage". The title is the card that makes the effect and the detail is
 * what the effect does. A label with no card keeps its text as the title.
 */
export function orderedEffect(label: string): OrderedEffect {
  const separator = label.lastIndexOf(SOURCE_SEPARATOR);
  if (separator === NOT_FOUND) return { title: label };
  const source = label.slice(0, separator);
  const effect = capitalized(label.slice(separator + SOURCE_SEPARATOR.length));
  return source === '' ? { title: effect } : { title: source, detail: effect };
}
