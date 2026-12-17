import { describe, expect, it } from 'vitest';
import { decisionHelp } from './decisionNotes';

const DRAW_NEXT = 'draw it next';

describe('decisionHelp wording', () => {
  it('does not promise that a card kept by a scry is the next draw', () => {
    const { note } = decisionHelp('Put Island on the bottom of your library?');

    expect(note).toContain('No keeps it on top of your library.');
    expect(note).not.toContain(DRAW_NEXT);
  });

  it('does not promise that a card kept by a surveil is the next draw', () => {
    const { note } = decisionHelp('Put Generous Ent into your graveyard?');

    expect(note).toContain('No keeps it on top of your library.');
    expect(note).not.toContain(DRAW_NEXT);
  });

  it('says a paid shock land still enters tapped when an effect puts it there tapped', () => {
    expect(decisionHelp('Pay 2 life?').note).toContain(
      'Pay and the land enters untapped, unless an effect puts it onto the battlefield tapped.',
    );
  });
});
