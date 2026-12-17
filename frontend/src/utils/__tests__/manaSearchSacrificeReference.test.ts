import { describe, expect, it } from 'vitest';
import { assignMana, emptyAvailable, MANA_TYPES, planSources } from '../manaSearch';
import type { Available, ManaSource, SourceOption, SymbolRequirement } from '../manaSearch';
import { assignSacrifices } from '../sacrificeAssignment';
import type { SacrificeNeed } from '../sacrificeAssignment';
import { ManaType } from '@/types/enums';

const CASES = 1500;
const FIRST_SEED = 1;
const MOST_SOURCES = 5;
const MOST_OPTIONS = 3;
const MOST_SYMBOLS = 4;
const PERMANENTS = [30, 31, 32];
const MOST_SACRIFICED = 2;
const SACRIFICING_ONE_IN = 2;
const COIN_SIDES = 2;
const FEWEST_PAYABLE_CASES = CASES / 10;
const FEWEST_CASES_A_SACRIFICE_CHANGES = CASES / 20;
const UINT32_RANGE = 2 ** 32;
const MULBERRY_INCREMENT = 0x6d2b79f5;

interface Pick {
  source: number;
  option: number;
}

const SYMBOLS: SymbolRequirement[] = [
  { options: [ManaType.GREEN], generic: 0 },
  { options: [ManaType.RED], generic: 0 },
  { options: [ManaType.GREEN, ManaType.RED], generic: 0 },
  { options: [], generic: 1 },
  { options: [], generic: 2 },
];

function amounts(...manaTypes: ManaType[]): Available {
  const mana = emptyAvailable();
  for (const manaType of manaTypes) mana[manaType]++;
  return mana;
}

const PRODUCED: Available[] = [
  amounts(ManaType.GREEN),
  amounts(ManaType.RED),
  amounts(ManaType.COLORLESS),
  amounts(ManaType.GREEN, ManaType.GREEN),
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
  sources: ManaSource<Pick>[];
}

function caseFor(seed: number): Case {
  const random = mulberry32(seed);
  const need = (): SacrificeNeed | undefined => {
    if (random(SACRIFICING_ONE_IN) > 0) return undefined;
    const candidates = PERMANENTS.filter(() => random(COIN_SIDES) > 0);
    return { candidates, count: 1 + random(MOST_SACRIFICED) };
  };
  const cost = Array.from({ length: 1 + random(MOST_SYMBOLS) }, () => SYMBOLS[random(SYMBOLS.length)]);
  const sources = Array.from({ length: random(MOST_SOURCES + 1) }, (_, source) => ({
    options: Array.from({ length: 1 + random(MOST_OPTIONS) }, (_, option): SourceOption<Pick> => ({
      ability: { source, option },
      produced: PRODUCED[random(PRODUCED.length)],
      sacrifice: need(),
    })),
  }));
  return { cost, sources };
}

function plus(mana: Available, added: Available): Available {
  const sum = { ...mana };
  for (const manaType of MANA_TYPES) sum[manaType] += added[manaType];
  return sum;
}

function canSacrificeByTryingEveryChoice(needs: SacrificeNeed[], taken: ReadonlySet<number> = new Set()): boolean {
  const [need, ...rest] = needs;
  if (!need) return true;
  if (need.count === 0) return canSacrificeByTryingEveryChoice(rest, taken);
  return need.candidates.some((candidate) =>
    !taken.has(candidate)
    && canSacrificeByTryingEveryChoice(
      [{ candidates: need.candidates.filter((other) => other > candidate), count: need.count - 1 }, ...rest],
      new Set([...taken, candidate]),
    ));
}

function fewestTapsByTryingEveryChoice({ cost, sources }: Case): number | undefined {
  let fewest: number | undefined;
  const tryFrom = (source: number, mana: Available, needs: SacrificeNeed[]) => {
    if (source === sources.length) {
      const taps = needs.length;
      if ((fewest === undefined || taps < fewest) && assignMana(cost, mana) && canSacrificeByTryingEveryChoice(needs)) {
        fewest = taps;
      }
      return;
    }
    tryFrom(source + 1, mana, needs);
    for (const option of sources[source].options) {
      tryFrom(source + 1, plus(mana, option.produced), [...needs, option.sacrifice ?? { candidates: [], count: 0 }]);
    }
  };
  tryFrom(0, emptyAvailable(), []);
  return fewest;
}

describe('planSources with sacrifices against a search of every choice', () => {
  it('finds a payment with the fewest taps exactly when the permanents cover every sacrifice', () => {
    let payable = 0;
    let stoppedBySacrifice = 0;
    for (let seed = FIRST_SEED; seed < FIRST_SEED + CASES; seed++) {
      const tried = caseFor(seed);
      const { cost, sources } = tried;

      const plan = planSources(cost, emptyAvailable(), sources);

      const fewest = fewestTapsByTryingEveryChoice(tried);
      expect(plan?.length, `seed ${seed}`).toBe(fewest);
      const withoutSacrifices = sources.map((source) => ({
        options: source.options.map(({ ability, produced }) => ({ ability, produced })),
      }));
      if (planSources(cost, emptyAvailable(), withoutSacrifices)?.length !== fewest) stoppedBySacrifice++;
      if (!plan) continue;
      payable++;
      expect(new Set(plan.map((pick) => pick.source)).size, `seed ${seed}`).toBe(plan.length);
      const options = plan.map((pick) => sources[pick.source].options[pick.option]);
      const paidFrom = options.reduce((mana, option) => plus(mana, option.produced), emptyAvailable());
      expect(assignMana(cost, paidFrom), `seed ${seed}`).toBeDefined();
      const needs = options.flatMap((option) => (option.sacrifice ? [option.sacrifice] : []));
      const sacrificed = assignSacrifices(needs);
      expect(sacrificed, `seed ${seed}`).toBeDefined();
      const permanents = (sacrificed ?? []).flat();
      expect(new Set(permanents).size, `seed ${seed}`).toBe(permanents.length);
      needs.forEach((need, index) => {
        expect(sacrificed?.[index], `seed ${seed}`).toHaveLength(need.count);
        expect(need.candidates, `seed ${seed}`).toEqual(expect.arrayContaining(sacrificed?.[index] ?? []));
      });
    }
    expect(payable).toBeGreaterThan(FEWEST_PAYABLE_CASES);
    expect(stoppedBySacrifice).toBeGreaterThan(FEWEST_CASES_A_SACRIFICE_CHANGES);
  });
});
