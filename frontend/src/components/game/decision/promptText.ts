import type { ChooseNumberDecision } from '@/types/api';

const COUNTED_NOUN = /\b(\d+) ([A-Za-z]+)\(s\)/g;
const SINGULAR_COUNT = 1;
/** CR 107.14: the energy symbol, which a prompt spells out as a word. */
const ENERGY_SYMBOL = /\{E\}/g;
const ENERGY_WORD = 'energy';

/**
 * Turns the server's "1 card(s)" and "2 card(s)" into "1 card" and "2 cards",
 * and its "{E}" into the word energy.
 */
export function tidyPrompt(prompt: string): string {
  return prompt
    .replace(COUNTED_NOUN, (_match, count: string, noun: string) =>
      `${count} ${Number(count) === SINGULAR_COUNT ? noun : `${noun}s`}`)
    .replace(ENERGY_SYMBOL, ENERGY_WORD);
}

/** The numbers the player may choose, said in words. */
export function numberRange({ min, max }: Pick<ChooseNumberDecision, 'min' | 'max'>): string {
  return min === max ? `The only choice is ${min}.` : `Choose from ${min} to ${max}.`;
}

const QUESTION_MARK = '?';
export const USE_ABILITY_QUESTION = 'Do you want to do this?';

export function mayQuestion(prompt: string, abilityText: string | undefined): string {
  return abilityText !== undefined && prompt === `${abilityText}${QUESTION_MARK}` ? USE_ABILITY_QUESTION : prompt;
}
