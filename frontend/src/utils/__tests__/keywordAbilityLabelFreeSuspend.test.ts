import { describe, expect, it } from 'vitest';
import { activatedAbilityLabel } from '../keywordAbilityLabel';

describe('activatedAbilityLabel for a suspend cost of {0}', () => {
  it('reads as a plain suspend when the server writes the {0} cost as nothing', () => {
    expect(activatedAbilityLabel('Lotus Bloom', ', Exile this card: Suspend this card with three time counters on it', false))
      .toBe('Suspend Lotus Bloom');
  });
});
