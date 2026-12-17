import type { ChooseNumberDecision } from '@/types/api';

const COUNTED_NOUN = /\b(\d+) ([A-Za-z]+)\(s\)/g;
const SINGULAR_COUNT = 1;
/** CR 107.14: the energy symbol, which a prompt spells out as a word. */
const ENERGY_SYMBOL = /\{E\}/g;
const ENERGY_WORD = 'energy';
/** CR 601.2h: the prompt `cost_choice_prompt` in server/src/engine/actions/activate.rs sends for a cost that needs a choice. */
const COST_CHOICE = /^Choose an object to pay (.+)$/;
const COST_CHOICE_WORDS = 'Choose what pays this cost: $1';
const TARGET_RANGE = /\bbetween (\d+) and (\d+) target\b/;

function targetRange(_match: string, low: string, high: string): string {
  if (low !== high) return `between ${low} and ${high} targets`;
  return Number(low) === SINGULAR_COUNT ? `${low} target` : `${low} targets`;
}

/**
 * Turns the server's "1 card(s)" and "2 card(s)" into "1 card" and "2 cards",
 * its "{E}" into the word energy, and "Choose an object to pay Discard a card"
 * into "Choose what pays this cost: Discard a card", and "between 1 and 1
 * target" into "1 target".
 */
export function tidyPrompt(prompt: string): string {
  return prompt
    .replace(COST_CHOICE, COST_CHOICE_WORDS)
    .replace(TARGET_RANGE, targetRange)
    .replace(COUNTED_NOUN, (_match, count: string, noun: string) =>
      `${count} ${Number(count) === SINGULAR_COUNT ? noun : `${noun}s`}`)
    .replace(ENERGY_SYMBOL, ENERGY_WORD);
}

/** The numbers the player may choose, said in words. */
export function numberRange({ min, max }: Pick<ChooseNumberDecision, 'min' | 'max'>): string {
  return min === max ? `The only choice is ${min}.` : `Choose from ${min} to ${max}.`;
}
