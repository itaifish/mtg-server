import { describe, expect, it } from 'vitest';
import { decisionHelp } from './decisionNotes';

const DRAW_NEXT = 'draw it next';
const UNLESS = 'unless';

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

  it('says a paid shock land enters untapped, with no exception', () => {
    const { note } = decisionHelp('Pay 2 life?');

    expect(note).toContain('Pay and the land enters untapped. Do not pay and it enters tapped.');
    expect(note).not.toContain(UNLESS);
  });
});
