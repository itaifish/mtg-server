import { describe, expect, it } from 'vitest';
import { tidyPrompt } from './promptText';

describe('tidyPrompt', () => {
  it('makes one of a kind singular', () => {
    expect(tidyPrompt('Search your library (1 card(s) left to find)')).toBe('Search your library (1 card left to find)');
  });

  it('makes more than one plural', () => {
    expect(tidyPrompt('Discard 2 card(s) down to your maximum hand size')).toBe('Discard 2 cards down to your maximum hand size');
  });

  it('leaves text without a counted noun alone', () => {
    expect(tidyPrompt('Pay 2 life?')).toBe('Pay 2 life?');
  });
});
