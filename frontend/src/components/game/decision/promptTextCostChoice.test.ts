import { describe, expect, it } from 'vitest';
import { tidyPrompt } from './promptText';

describe('tidyPrompt cost choices', () => {
  it('names the cost the chosen object pays', () => {
    expect(tidyPrompt('Choose an object to pay Discard a card')).toBe('Choose what pays this cost: Discard a card');
  });

  it('leaves other prompts alone', () => {
    expect(tidyPrompt('Choose a card from the revealed hand')).toBe('Choose a card from the revealed hand');
  });
});
