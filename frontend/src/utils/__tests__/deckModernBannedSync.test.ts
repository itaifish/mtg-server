import { describe, expect, it } from 'vitest';
import rustBannedSource from '../../../../server/src/deck/modern_banned.rs?raw';
import { MODERN_BANNED } from '../deckModernBanned';

const RUST_LIST_START = 'pub const MODERN_BANNED';
const RUST_LIST_END = '];';
const RUST_STRING_LITERAL = /"((?:[^"\\]|\\.)*)"/g;

function rustBannedCards(): string[] {
  const block = rustBannedSource.slice(rustBannedSource.indexOf(RUST_LIST_START));
  const list = block.slice(0, block.indexOf(RUST_LIST_END));
  return [...list.matchAll(RUST_STRING_LITERAL)].map((match) => match[1]);
}

describe('MODERN_BANNED', () => {
  it('matches the server list', () => {
    expect([...MODERN_BANNED].sort()).toEqual(rustBannedCards().sort());
  });
});
