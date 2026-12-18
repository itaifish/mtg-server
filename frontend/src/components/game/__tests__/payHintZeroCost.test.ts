import { describe, expect, it } from 'vitest';
import { payHint } from '../CastingOverlay';

describe('payHint', () => {
  it('says that a {0} cost needs no mana', () => {
    expect(payHint(false, ['{0}'], false)).toBe('No mana is needed. Confirm to go ahead.');
  });

  it('asks for mana for a cost with a colored symbol', () => {
    expect(payHint(false, ['{1}', '{U}'], false)).toBe('Tap lands to add mana, then confirm.');
  });
});
