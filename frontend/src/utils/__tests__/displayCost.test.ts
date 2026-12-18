import { describe, expect, it } from 'vitest';
import { displayCost } from '../displayCost';

describe('displayCost', () => {
  it('joins the generic symbols so {1}{U}{4} reads as {5}{U}', () => {
    expect(displayCost(['{1}', '{U}', '{4}'])).toEqual(['{5}', '{U}']);
  });

  it('leaves one generic symbol where it is', () => {
    expect(displayCost(['{3}', '{R}'])).toEqual(['{3}', '{R}']);
  });

  it('moves the joined generic to the position of the first one', () => {
    expect(displayCost(['{U}', '{2}', '{G}', '{2}'])).toEqual(['{U}', '{4}', '{G}']);
  });
});
