import { describe, expect, it } from 'vitest';
import { mayQuestion, USE_ABILITY_QUESTION } from './promptText';

const TALENT_TEXT = 'Whenever you cast a noncreature spell, you may discard a card. If you do, draw a card.';

describe('mayQuestion', () => {
  it('asks a short question when the prompt is the ability text with a question mark', () => {
    expect(mayQuestion(`${TALENT_TEXT}?`, TALENT_TEXT)).toBe(USE_ABILITY_QUESTION);
  });

  it('keeps a prompt that says more than the ability text', () => {
    expect(mayQuestion('Cast Rift Bolt without paying its mana cost?', TALENT_TEXT))
      .toBe('Cast Rift Bolt without paying its mana cost?');
  });

  it('keeps the prompt when the dialog shows no ability text', () => {
    expect(mayQuestion(`${TALENT_TEXT}?`, undefined)).toBe(`${TALENT_TEXT}?`);
  });
});
