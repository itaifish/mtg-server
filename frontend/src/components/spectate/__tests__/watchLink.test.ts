import { describe, expect, it } from 'vitest';
import { watchPath, watchUrl } from '../watchLink';

describe('watch links', () => {
  it('builds the watch path of a game', () => {
    expect(watchPath('g1')).toBe('/games/g1/watch');
  });

  it('escapes the game id', () => {
    expect(watchPath('a/b')).toBe('/games/a%2Fb/watch');
  });

  it('builds a full URL on the given origin', () => {
    expect(watchUrl('g1', 'https://lasagna.example')).toBe('https://lasagna.example/games/g1/watch');
  });
});
