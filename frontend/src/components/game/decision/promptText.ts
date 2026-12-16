const COUNTED_NOUN = /\b(\d+) ([A-Za-z]+)\(s\)/g;
const SINGULAR_COUNT = 1;

/** Turns the server's "1 card(s)" and "2 card(s)" into "1 card" and "2 cards". */
export function tidyPrompt(prompt: string): string {
  return prompt.replace(COUNTED_NOUN, (_match, count: string, noun: string) =>
    `${count} ${Number(count) === SINGULAR_COUNT ? noun : `${noun}s`}`);
}
