import { describe, expect, it } from 'vitest';
import { decisionHelp, SPLICE_POOL_NOTE, SPLICE_PROMPT } from './decisionNotes';

describe('decisionHelp', () => {
  it('says what each answer of a surveil does', () => {
    const help = decisionHelp('Put Generous Ent into your graveyard?');

    expect(help.note).toMatch(/^Surveil:/);
    expect(help).toMatchObject({ yesLabel: 'Yes, graveyard', noLabel: 'No, keep on top' });
  });

  it('says what each answer of a scry does', () => {
    expect(decisionHelp('Put Island on the bottom of your library?')).toMatchObject({
      yesLabel: 'Yes, bottom',
      noLabel: 'No, keep on top',
    });
  });

  it('explains the life payment of a shock land', () => {
    const help = decisionHelp('Pay 2 life?');

    expect(help.note).toContain('enters untapped');
    expect(help.noLabel).toBe('No, enter tapped');
  });

  it('says that putting a land onto the battlefield is not the land drop', () => {
    expect(decisionHelp('You may put a land card from your hand onto the battlefield').note).toContain('not your land drop');
  });

  it('keeps the splice note', () => {
    expect(decisionHelp(SPLICE_PROMPT).note).toBe(SPLICE_POOL_NOTE);
  });

  it('adds nothing to a prompt that says enough', () => {
    expect(decisionHelp('Choose the value of X')).toEqual({});
  });
});
