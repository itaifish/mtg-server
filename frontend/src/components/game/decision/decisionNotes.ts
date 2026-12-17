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

/** What the dialog adds to a server prompt: a line under it, and words for the yes and no buttons. */
export interface DecisionHelp {
  note?: string;
  yesLabel?: string;
  noLabel?: string;
}

interface PromptRule {
  prompt: RegExp;
  help: DecisionHelp;
}

/**
 * The prompts the server sends with no word about what each answer does.
 * The patterns follow the prompts of server/src/engine/actions/resolve/look.rs
 * (scry and surveil), server/src/engine/actions/etb.rs (a cost to enter
 * untapped) and the "put a land" prompts of the ramp cards.
 */
const PROMPT_RULES: readonly PromptRule[] = [
  { prompt: new RegExp(`^${SPLICE_PROMPT}$`), help: { note: SPLICE_POOL_NOTE } },
  {
    prompt: /^Put .+ on the bottom of your library\?$/,
    help: {
      note: 'Scry: Yes puts the card on the bottom of your library. No keeps it on top of your library.',
      yesLabel: 'Yes, bottom',
      noLabel: 'No, keep on top',
    },
  },
  {
    prompt: /^Put .+ into your graveyard\?$/,
    help: {
      note: 'Surveil: Yes puts the card into your graveyard. No keeps it on top of your library.',
      yesLabel: 'Yes, graveyard',
      noLabel: 'No, keep on top',
    },
  },
  {
    prompt: /^Pay \d+ life\?$/,
    help: {
      note: 'Shock lands such as Godless Shrine ask this as they enter. Pay and the land enters untapped, unless an effect puts it onto the battlefield tapped. Do not pay and it enters tapped.',
      yesLabel: 'Yes, pay',
      noLabel: 'No, enter tapped',
    },
  },
  {
    prompt: /^You may put a land card from your hand onto the battlefield$/,
    help: { note: 'Putting a land onto the battlefield this way is not your land drop for the turn. Confirm with none selected to put no land.' },
  },
];

/** The help for a prompt, or an empty one when the prompt says enough. */
export function decisionHelp(prompt: string): DecisionHelp {
  return PROMPT_RULES.find((rule) => rule.prompt.test(prompt))?.help ?? {};
}
