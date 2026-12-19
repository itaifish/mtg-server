import { AutoPassMode } from '@/types/enums';

/** The auto-pass modes of "Pass until", which the server ends early when the player has something new to decide. */
export type PassUntilMode =
  | typeof AutoPassMode.UNTIL_STACK_EMPTY
  | typeof AutoPassMode.UNTIL_END_OF_TURN
  | typeof AutoPassMode.UNTIL_MY_NEXT_TURN;

interface PassUntilText {
  /** The text of the button that starts the mode. */
  option: string;
  /** What the action bar says while the server passes in the mode. */
  status: string;
}

export const PASS_UNTIL_TEXT = {
  [AutoPassMode.UNTIL_STACK_EMPTY]: {
    option: 'Stack is empty',
    status: 'Passing until the stack is empty',
  },
  [AutoPassMode.UNTIL_END_OF_TURN]: {
    option: 'End of turn',
    status: 'Passing until the end of the turn',
  },
  [AutoPassMode.UNTIL_MY_NEXT_TURN]: {
    option: 'My next turn',
    status: 'Passing until your next turn',
  },
} as const satisfies Record<PassUntilMode, PassUntilText>;

export const PASS_UNTIL_MODES = Object.keys(PASS_UNTIL_TEXT) as PassUntilMode[];

export const PASS_UNTIL_NOTE =
  'Stops early when you have a choice to make, or when an opponent casts a spell, activates an ability or attacks you.';

export const PASS_UNTIL_EMPTY_STACK_NOTE = 'The stack is already empty.';

export function isPassUntilMode(mode: AutoPassMode | undefined): mode is PassUntilMode {
  return mode !== undefined && mode in PASS_UNTIL_TEXT;
}
