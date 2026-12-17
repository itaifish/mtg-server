import { describe, expect, it } from 'vitest';
import rustManaConversionSource from '../../../../server/src/conversions/mana.rs?raw';
import { ManaRestriction } from '../models';

const RUST_RESTRICTION_NAME = /const \w+: &str = "(\w+)";/g;

function serverRestrictionNames(): string[] {
  return [...rustManaConversionSource.matchAll(RUST_RESTRICTION_NAME)].map((match) => match[1]);
}

describe('ManaRestriction', () => {
  it('matches every restriction name the server conversion sends', () => {
    expect([...Object.values(ManaRestriction)].sort()).toEqual(serverRestrictionNames().sort());
  });
});
