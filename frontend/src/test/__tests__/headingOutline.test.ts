import { describe, expect, it } from 'vitest';
import { headingLevels, skippedHeadingLevels } from '../headingOutline';

describe('headingOutline', () => {
  it('reads heading levels in document order', () => {
    const root = document.createElement('div');
    root.innerHTML = '<h1>Page</h1><section><h2>Part</h2><h3>Detail</h3></section><h2>Next</h2>';
    expect(headingLevels(root)).toEqual([1, 2, 3, 2]);
  });

  it('finds a heading that skips a level', () => {
    expect(skippedHeadingLevels([1, 3, 2, 4])).toEqual([3, 4]);
  });

  it('accepts a return to a higher level', () => {
    expect(skippedHeadingLevels([1, 2, 3, 2, 1, 2])).toEqual([]);
  });

  it('starts below the parent heading', () => {
    expect(skippedHeadingLevels([2], 1)).toEqual([]);
    expect(skippedHeadingLevels([3], 1)).toEqual([3]);
    expect(skippedHeadingLevels([2])).toEqual([2]);
  });
});
