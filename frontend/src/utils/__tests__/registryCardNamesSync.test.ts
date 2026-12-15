import { describe, expect, it } from 'vitest';
import rustRegistrySource from '../../../../server/src/cards/tests_completeness.rs?raw';
import { REGISTRY_CARD_NAMES } from '../registryCardNames';

const RUST_LIST_START = 'const REGISTERED_CARDS';
const RUST_LIST_END = '];';
const RUST_STRING_LITERAL = /"((?:[^"\\]|\\.)*)"/g;

function rustRegisteredCards(): string[] {
  const block = rustRegistrySource.slice(rustRegistrySource.indexOf(RUST_LIST_START));
  const list = block.slice(0, block.indexOf(RUST_LIST_END));
  return [...list.matchAll(RUST_STRING_LITERAL)].map((match) => match[1]);
}

describe('REGISTRY_CARD_NAMES', () => {
  it('matches the server registry', () => {
    expect([...REGISTRY_CARD_NAMES].sort()).toEqual(rustRegisteredCards().sort());
  });
});
