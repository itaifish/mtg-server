import { describe, expect, it } from 'vitest';
import { tidyPrompt } from './promptText';

describe('tidyPrompt target counts', () => {
  it('says one target when the range is one to one', () => {
    expect(tidyPrompt('Choose between 1 and 1 target')).toBe('Choose 1 target');
  });

  it('keeps a real range and makes the noun plural', () => {
    expect(tidyPrompt('Choose between 0 and 2 target')).toBe('Choose between 0 and 2 targets');
    expect(tidyPrompt('Choose between 2 and 2 target')).toBe('Choose 2 targets');
  });
});
