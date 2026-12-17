import { describe, expect, it } from 'vitest';
import { makeAffordabilityCheck } from '../affordability';
import { LegalActionType } from '@/types/enums';
import type { LegalAction, ManaPoolInfo } from '@/types/models';

const COLOR_SLOTS = ['white', 'blue', 'black', 'red', 'green'] as const;
const CHECK_BOUND_MS = 5;
const TIMED_RUNS = 5;
const LAND_COUNTS = [8, 10];
const UNPAYABLE_COSTS = [
  ['{C}', '{1}'],
  ['{C}', '{W/U}', '{B/R}', '{2}'],
  ['{9}', '{W}', '{U}'],
].map((cost) => ({ cost, printed: cost.join('') }));

function pool(colored?: (typeof COLOR_SLOTS)[number]): ManaPoolInfo {
  const slot = (key: keyof ManaPoolInfo) => ({ unrestricted: key === colored ? 1 : 0 });
  return {
    white: slot('white'),
    blue: slot('blue'),
    black: slot('black'),
    red: slot('red'),
    green: slot('green'),
    colorless: slot('colorless'),
  };
}

/** CR 305.6: a land with every basic land type, as Leyline of the Guildpact makes it, with the ability of its printed type listed first. */
function fiveColorLand(objectId: number): LegalAction[] {
  const printed = COLOR_SLOTS[objectId % COLOR_SLOTS.length];
  return [printed, ...COLOR_SLOTS.filter((slot) => slot !== printed)].map((slot, abilityIndex) => ({
    actionType: LegalActionType.ACTIVATE_MANA_ABILITY,
    objectId,
    abilityIndex,
    manaProduced: pool(slot),
  }));
}

function fastestRunMs(run: () => unknown): number {
  let fastest = Infinity;
  for (let timed = 0; timed < TIMED_RUNS && fastest >= CHECK_BOUND_MS; timed++) {
    const start = performance.now();
    run();
    fastest = Math.min(fastest, performance.now() - start);
  }
  return fastest;
}

describe('makeAffordabilityCheck with lands that add all five colors', () => {
  describe.each(LAND_COUNTS)('%i untapped lands', (lands) => {
    const manaAbilities = Array.from({ length: lands }, (_, objectId) => fiveColorLand(objectId)).flat();
    const isAffordable = makeAffordabilityCheck(pool(), manaAbilities);

    it.each(UNPAYABLE_COSTS)(`says no to $printed in under ${CHECK_BOUND_MS} ms`, ({ cost }) => {
      expect(isAffordable(cost)).toBe(false);
      expect(fastestRunMs(() => isAffordable(cost))).toBeLessThan(CHECK_BOUND_MS);
    });

    it('says yes to a cost of every color', () => {
      expect(isAffordable(['{W}', '{U}', '{B}', '{R}', '{G}', `{${lands - COLOR_SLOTS.length}}`])).toBe(true);
    });
  });
});
