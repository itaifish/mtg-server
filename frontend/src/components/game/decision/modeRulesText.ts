const MODE_BULLET = '•';
const MODE_NAME_SEPARATOR = ' — ';

/**
 * CR 700.2: the rules text of one mode of a modal card, read from the card's
 * oracle text. A mode with a name, as in "• Alter the Past — Exile target
 * card from a graveyard.", is found by that name. Undefined when no line names
 * the mode, so the button keeps only the server's label.
 */
export function modeRulesText(oracleText: string | undefined, label: string): string | undefined {
  const line = (oracleText ?? '').split('\n')
    .map((text) => text.trim())
    .find((text) => text.startsWith(MODE_BULLET) && text.slice(MODE_BULLET.length).trim().startsWith(`${label}${MODE_NAME_SEPARATOR}`));
  return line?.slice(line.indexOf(MODE_NAME_SEPARATOR) + MODE_NAME_SEPARATOR.length);
}
