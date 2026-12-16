/** The prompt of the splice choice, as `SPLICE_PROMPT` in server/src/engine/actions/cast/ask.rs sends it. */
export const SPLICE_PROMPT = 'Choose cards to reveal from your hand and splice onto the spell';

/**
 * CR 702.47a: the server offers a splice only when the mana pool already
 * holds the splice cost on top of the spell's cost. Auto-tap pays the
 * spell's cost only, so a player who wants to splice adds the extra mana
 * before the cast.
 */
export const SPLICE_POOL_NOTE =
  'You can splice because your mana pool holds enough for a splice cost on top of the spell. '
  + 'The splice cost is paid from that mana. To splice another time, tap the extra lands before you cast.';

const NOTE_BY_PROMPT: Readonly<Record<string, string>> = {
  [SPLICE_PROMPT]: SPLICE_POOL_NOTE,
};

/** A line that explains why the server asks this, shown under its prompt. */
export function decisionNote(prompt: string): string | undefined {
  return NOTE_BY_PROMPT[prompt];
}
