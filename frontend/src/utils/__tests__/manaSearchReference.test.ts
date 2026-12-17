import { describe, expect, it } from 'vitest';
import { assignMana, emptyAvailable, MANA_TYPES, planSources } from '../manaSearch';
import type { Available, ManaSource, SymbolRequirement } from '../manaSearch';
import { ManaType } from '@/types/enums';

const CASES = 1500;
const FIRST_SEED = 1;
const MOST_SOURCES = 5;
const MOST_OPTIONS = 3;
const MOST_SYMBOLS = 5;
const MOST_POOL_MANA = 2;
const UINT32_RANGE = 2 ** 32;
const MULBERRY_INCREMENT = 0x6d2b79f5;

interface Pick {
  source: number;
  option: number;
}

const SYMBOLS: SymbolRequirement[] = [
  { options: [ManaType.WHITE], generic: 0 },
  { options: [ManaType.BLUE], generic: 0 },
  { options: [ManaType.BLACK], generic: 0 },
  { options: [ManaType.COLORLESS], generic: 0 },
  { options: [ManaType.WHITE, ManaType.BLUE], generic: 0 },
  { options: [ManaType.BLACK, ManaType.RED], generic: 0 },
  { options: [ManaType.WHITE], generic: 2 },
  { options: [], generic: 1 },
  { options: [], generic: 2 },
];

function amounts(...manaTypes: ManaType[]): Available {
  const mana = emptyAvailable();
  for (const manaType of manaTypes) mana[manaType]++;
  return mana;
}

const PRODUCED: Available[] = [
  ...MANA_TYPES.map((manaType) => amounts(manaType)),
  amounts(ManaType.COLORLESS, ManaType.COLORLESS),
  amounts(ManaType.GREEN, ManaType.BLUE),
  amounts(ManaType.WHITE, ManaType.WHITE),
];

function mulberry32(seed: number): (limit: number) => number {
  let state = seed;
  return (limit) => {
    state = (state + MULBERRY_INCREMENT) | 0;
    let mixed = Math.imul(state ^ (state >>> 15), 1 | state);
    mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed;
    return Math.floor((((mixed ^ (mixed >>> 14)) >>> 0) / UINT32_RANGE) * limit);
  };
}

interface Case {
  cost: SymbolRequirement[];
  pool: Available;
  sources: ManaSource<Pick>[];
}

function caseFor(seed: number): Case {
  const random = mulberry32(seed);
  const cost = Array.from({ length: 1 + random(MOST_SYMBOLS) }, () => SYMBOLS[random(SYMBOLS.length)]);
  const pool = amounts(...Array.from({ length: random(MOST_POOL_MANA + 1) }, () => MANA_TYPES[random(MANA_TYPES.length)]));
  const sources = Array.from({ length: random(MOST_SOURCES + 1) }, (_, source) => ({
    options: Array.from({ length: 1 + random(MOST_OPTIONS) }, (_, option) => ({
      ability: { source, option },
      produced: PRODUCED[random(PRODUCED.length)],
    })),
  }));
  return { cost, pool, sources };
}

function plus(mana: Available, added: Available): Available {
  const sum = { ...mana };
  for (const manaType of MANA_TYPES) sum[manaType] += added[manaType];
  return sum;
}

function fewestTapsByTryingEveryChoice({ cost, pool, sources }: Case): number | undefined {
  let fewest: number | undefined;
  const tryFrom = (source: number, mana: Available, taps: number) => {
    if (source === sources.length) {
      if (assignMana(cost, mana) && (fewest === undefined || taps < fewest)) fewest = taps;
      return;
    }
    tryFrom(source + 1, mana, taps);
    for (const option of sources[source].options) tryFrom(source + 1, plus(mana, option.produced), taps + 1);
  };
  tryFrom(0, pool, 0);
  return fewest;
}

describe('planSources against a search of every choice', () => {
  it('finds a payment with the fewest taps exactly when one exists, and leaves the pool as it was', () => {
    for (let seed = FIRST_SEED; seed < FIRST_SEED + CASES; seed++) {
      const tried = caseFor(seed);
      const { cost, pool, sources } = tried;

      const poolBefore = { ...pool };

      const plan = planSources(cost, pool, sources);

      expect(pool, `seed ${seed}`).toEqual(poolBefore);
      expect(plan?.length, `seed ${seed}`).toBe(fewestTapsByTryingEveryChoice(tried));
      if (!plan) continue;
      expect(new Set(plan.map((pick) => pick.source)).size, `seed ${seed}`).toBe(plan.length);
      const paidFrom = plan.reduce((mana, pick) => plus(mana, sources[pick.source].options[pick.option].produced), pool);
      expect(assignMana(cost, paidFrom), `seed ${seed}`).toBeDefined();
    }
  });
});
