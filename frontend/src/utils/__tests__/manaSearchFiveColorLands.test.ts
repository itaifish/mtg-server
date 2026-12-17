import { describe, expect, it } from 'vitest';
import { assignMana, emptyAvailable, planSources } from '../manaSearch';
import type { Available, ManaSource, SymbolRequirement } from '../manaSearch';
import { ManaType } from '@/types/enums';

const COLORS = [ManaType.WHITE, ManaType.BLUE, ManaType.BLACK, ManaType.RED, ManaType.GREEN];
const SEARCH_BOUND_MS = 5;
const TIMED_RUNS = 5;
const LAND_COUNTS = [8, 10, 12];

interface LandAbility {
  land: number;
  manaType: ManaType;
}

function one(manaType: ManaType): Available {
  return { ...emptyAvailable(), [manaType]: 1 };
}

function colored(manaType: ManaType): SymbolRequirement {
  return { options: [manaType], generic: 0 };
}

function hybrid(first: ManaType, second: ManaType): SymbolRequirement {
  return { options: [first, second], generic: 0 };
}

function generic(amount: number): SymbolRequirement {
  return { options: [], generic: amount };
}

function option(land: number, manaType: ManaType) {
  return { ability: { land, manaType }, produced: one(manaType) };
}

/** CR 305.6: a land with every basic land type has all five mana abilities. The server lists the ability of the printed type first. */
function fiveColorLand(land: number): ManaSource<LandAbility> {
  const printed = COLORS[land % COLORS.length];
  const order = [printed, ...COLORS.filter((manaType) => manaType !== printed)];
  return { options: order.map((manaType) => option(land, manaType)) };
}

function fiveColorLands(count: number): ManaSource<LandAbility>[] {
  return Array.from({ length: count }, (_, land) => fiveColorLand(land));
}

function manaOf(plan: LandAbility[]): Available {
  const mana = emptyAvailable();
  for (const ability of plan) mana[ability.manaType]++;
  return mana;
}

function fastestRunMs(run: () => unknown): number {
  let fastest = Infinity;
  for (let timed = 0; timed < TIMED_RUNS && fastest >= SEARCH_BOUND_MS; timed++) {
    const start = performance.now();
    run();
    fastest = Math.min(fastest, performance.now() - start);
  }
  return fastest;
}

const UNPAYABLE_COSTS: Record<string, (lands: number) => SymbolRequirement[]> = {
  'one mana more than the lands add': (lands) => [generic(lands - 1), colored(ManaType.WHITE), colored(ManaType.BLUE)],
  'a colorless symbol no land pays': () => [colored(ManaType.COLORLESS), generic(1)],
  'hybrid symbols beside a colorless symbol': () => [
    colored(ManaType.COLORLESS),
    hybrid(ManaType.WHITE, ManaType.BLUE),
    hybrid(ManaType.BLACK, ManaType.RED),
    generic(2),
  ],
  'more colored symbols than lands': (lands) => Array.from({ length: lands + 1 }, (_, index) => colored(COLORS[index % COLORS.length])),
};

describe('planSources with lands that add all five colors', () => {
  describe.each(LAND_COUNTS)('%i untapped lands', (lands) => {
    it.each(Object.keys(UNPAYABLE_COSTS))(`finds no payment for %s in under ${SEARCH_BOUND_MS} ms`, (name) => {
      const cost = UNPAYABLE_COSTS[name](lands);
      const sources = fiveColorLands(lands);

      expect(planSources(cost, emptyAvailable(), sources)).toBeUndefined();
      expect(fastestRunMs(() => planSources(cost, emptyAvailable(), sources))).toBeLessThan(SEARCH_BOUND_MS);
    });

    it(`pays a cost of every color in under ${SEARCH_BOUND_MS} ms`, () => {
      const cost = [generic(lands - COLORS.length), ...COLORS.map(colored)];
      const sources = fiveColorLands(lands);

      const plan = planSources(cost, emptyAvailable(), sources);

      expect(plan).toHaveLength(lands);
      expect(new Set(plan?.map((ability) => ability.land)).size).toBe(lands);
      expect(assignMana(cost, manaOf(plan ?? []))).toBeDefined();
      expect(fastestRunMs(() => planSources(cost, emptyAvailable(), sources))).toBeLessThan(SEARCH_BOUND_MS);
    });
  });

  it('taps each land for a different color when the cost names all five', () => {
    const plan = planSources(COLORS.map(colored), emptyAvailable(), fiveColorLands(COLORS.length));

    expect(plan?.map((ability) => ability.manaType)).toEqual(COLORS);
    expect(new Set(plan?.map((ability) => ability.land)).size).toBe(COLORS.length);
  });

  it('taps a land once when it lists the same mana twice', () => {
    const red = colored(ManaType.RED);
    const printedRedFirst = (land: number) => ({ options: [option(land, ManaType.RED), ...fiveColorLand(land).options] });

    const plan = planSources([red, red], emptyAvailable(), [printedRedFirst(0), printedRedFirst(1)]);

    expect(plan?.map((ability) => ability.land).sort()).toEqual([0, 1]);
    expect(planSources([red, red, red], emptyAvailable(), [printedRedFirst(0), printedRedFirst(1)])).toBeUndefined();
  });

  it('keeps a five-color land untapped when a basic land pays generic mana', () => {
    const basic = { options: [option(COLORS.length, ManaType.RED)] };

    const plan = planSources([generic(1)], emptyAvailable(), [fiveColorLand(0), basic]);

    expect(plan).toEqual([basic.options[0].ability]);
  });
});
