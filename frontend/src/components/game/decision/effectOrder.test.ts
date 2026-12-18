import { describe, expect, it } from 'vitest';
import { decisionHelp, DAMAGE_EFFECT_ORDER_PROMPT, ZONE_EFFECT_ORDER_PROMPT } from './decisionNotes';
import { orderedEffect } from './effectOrder';

describe('orderedEffect', () => {
  it('splits the card that makes the effect from what the effect does', () => {
    expect(orderedEffect('Deflecting Palm: prevent the damage'))
      .toEqual({ title: 'Deflecting Palm', detail: 'Prevent the damage' });
    expect(orderedEffect('Ral, Monsoon Mage: it deals 1 more damage'))
      .toEqual({ title: 'Ral, Monsoon Mage', detail: 'It deals 1 more damage' });
  });

  it('keeps a colon that is part of the card name', () => {
    expect(orderedEffect('Circle of Protection: Red: prevent the damage'))
      .toEqual({ title: 'Circle of Protection: Red', detail: 'Prevent the damage' });
  });

  it('keeps a label with no card as the title', () => {
    expect(orderedEffect('Exile it instead of letting it die')).toEqual({ title: 'Exile it instead of letting it die' });
  });

  it('uses the effect as the title when the server could not name the card', () => {
    expect(orderedEffect(': prevent the damage')).toEqual({ title: 'Prevent the damage' });
  });
});

describe('decisionHelp for a CR 616.1 order choice', () => {
  it('says that the chosen effect applies first to the damage', () => {
    const help = decisionHelp(DAMAGE_EFFECT_ORDER_PROMPT);

    expect(help.effectOrder).toBe(true);
    expect(help.note).toBe(
      'More than one effect changes this damage. The effect you choose applies first. '
      + 'Each other effect then applies to the result, if it still can.',
    );
  });

  it('says the same for the replacement effects of a zone change', () => {
    const help = decisionHelp(ZONE_EFFECT_ORDER_PROMPT);

    expect(help.effectOrder).toBe(true);
    expect(help.note).toContain('The effect you choose applies first.');
  });

  it('leaves any other mode choice alone', () => {
    expect(decisionHelp('Choose a mode').effectOrder).toBeUndefined();
  });
});
