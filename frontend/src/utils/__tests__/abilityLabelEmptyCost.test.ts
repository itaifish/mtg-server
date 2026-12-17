import { describe, expect, it } from 'vitest';
import { abilityLabel } from '../abilityLabel';

describe('abilityLabel with an empty first cost', () => {
  it('drops the comma a {0} cost leaves in front', () => {
    expect(abilityLabel(', Exile this card: Suspend this card with three time counters on it'))
      .toBe('Exile this card: Suspend this card with three time counters on it');
  });
});
