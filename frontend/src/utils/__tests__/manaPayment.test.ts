import { describe, it, expect } from 'vitest';
import { buildManaPayment, canPayManaCost, nextManaAbilityToTap } from '../manaPayment';
import { LegalActionType, ManaType } from '@/types/enums';
import type { LegalAction, ManaPoolInfo } from '@/types/models';

type PoolAmounts = Partial<Record<keyof ManaPoolInfo, number>>;

function pool(amounts: PoolAmounts = {}): ManaPoolInfo {
  const slot = (key: keyof ManaPoolInfo) => ({ unrestricted: amounts[key] ?? 0 });
  return {
    white: slot('white'),
    blue: slot('blue'),
    black: slot('black'),
    red: slot('red'),
    green: slot('green'),
    colorless: slot('colorless'),
  };
}

function source(objectId: number, produced: PoolAmounts, abilityIndex = 0): LegalAction {
  return {
    actionType: LegalActionType.ACTIVATE_MANA_ABILITY,
    objectId,
    abilityIndex,
    manaProduced: pool(produced),
  };
}

const FOREST = source(1, { green: 1 });
const MOUNTAIN = source(2, { red: 1 });
const PLAINS = source(3, { white: 1 });
const WASTES = source(4, { colorless: 1 });

describe('buildManaPayment', () => {
  it('pays a colored symbol with mana of its color', () => {
    expect(buildManaPayment(['{R}'], pool({ red: 1, green: 1 }))).toEqual([
      { paidWith: [ManaType.RED] },
    ]);
  });

  it('reads every color letter of CR 107.4', () => {
    const cost = ['{W}', '{U}', '{B}', '{R}', '{G}', '{C}'];
    const full = pool({ white: 1, blue: 1, black: 1, red: 1, green: 1, colorless: 1 });

    expect(buildManaPayment(cost, full)).toEqual([
      { paidWith: [ManaType.WHITE] },
      { paidWith: [ManaType.BLUE] },
      { paidWith: [ManaType.BLACK] },
      { paidWith: [ManaType.RED] },
      { paidWith: [ManaType.GREEN] },
      { paidWith: [ManaType.COLORLESS] },
    ]);
  });

  it('keeps colored mana for the colored symbol when generic comes first', () => {
    const payment = buildManaPayment(['{1}', '{R}'], pool({ red: 1, green: 1 }));

    expect(payment).toEqual([
      { paidWith: [ManaType.GREEN] },
      { paidWith: [ManaType.RED] },
    ]);
  });

  it('pays a generic symbol with as many mana as its number', () => {
    const payment = buildManaPayment(['{3}'], pool({ green: 2, red: 1 }));

    expect(payment).toHaveLength(1);
    expect(payment[0].paidWith).toHaveLength(3);
    expect([...payment[0].paidWith].sort()).toEqual([ManaType.GREEN, ManaType.GREEN, ManaType.RED]);
  });

  it('reads a generic number with more than one digit', () => {
    const payment = buildManaPayment(['{12}'], pool({ green: 12 }));

    expect(payment[0].paidWith).toHaveLength(12);
  });

  it('pays {0} with no mana and {X} with the announced X', () => {
    expect(buildManaPayment(['{0}', '{X}'], pool({ green: 3 }), { x: 2 })).toEqual([
      { paidWith: [] },
      { paidWith: [ManaType.GREEN, ManaType.GREEN] },
    ]);
  });

  it('pays a hybrid symbol with whichever half is in the pool', () => {
    expect(buildManaPayment(['{W/U}'], pool({ blue: 1 }))).toEqual([
      { paidWith: [ManaType.BLUE] },
    ]);
  });

  it('lets a single-color symbol choose before a hybrid symbol', () => {
    const payment = buildManaPayment(['{R/W}', '{R}'], pool({ red: 1, white: 1 }));

    expect(payment).toEqual([
      { paidWith: [ManaType.WHITE] },
      { paidWith: [ManaType.RED] },
    ]);
  });

  it('pays a monocolored hybrid symbol with its color, or with two of any type', () => {
    expect(buildManaPayment(['{2/W}'], pool({ white: 1, green: 2 }))).toEqual([
      { paidWith: [ManaType.WHITE] },
    ]);
    expect(buildManaPayment(['{2/W}'], pool({ green: 2 }))).toEqual([
      { paidWith: [ManaType.GREEN, ManaType.GREEN] },
    ]);
  });

  it('pays a Phyrexian symbol with its color', () => {
    expect(buildManaPayment(['{B/P}'], pool({ black: 1 }))).toEqual([
      { paidWith: [ManaType.BLACK] },
    ]);
  });

  it('returns one entry per symbol even when the pool is short', () => {
    const payment = buildManaPayment(['{2}', '{R}'], pool({ green: 1 }));

    expect(payment).toEqual([
      { paidWith: [ManaType.GREEN] },
      { paidWith: [ManaType.RED] },
    ]);
  });

  it('does not read the old Rust debug text as a symbol', () => {
    expect(buildManaPayment(['Colored(Red)', 'Generic(2)'], pool({ red: 3 }))).toEqual([
      { paidWith: [] },
      { paidWith: [] },
    ]);
  });

  it('returns no entries for an empty cost', () => {
    expect(buildManaPayment([], pool({ red: 1 }))).toEqual([]);
  });
});

describe('canPayManaCost', () => {
  it('is true when the pool covers every symbol', () => {
    expect(canPayManaCost(['{1}', '{R}'], pool({ red: 1, green: 1 }))).toBe(true);
    expect(canPayManaCost([], pool())).toBe(true);
  });

  it('is false when the total is enough but the color is wrong', () => {
    expect(canPayManaCost(['{1}', '{R}'], pool({ green: 2 }))).toBe(false);
  });

  it('is false when generic mana is short', () => {
    expect(canPayManaCost(['{2}', '{R}'], pool({ red: 2 }))).toBe(false);
  });

  it('does not let colorless mana pay a colored symbol', () => {
    expect(canPayManaCost(['{G}'], pool({ colorless: 1 }))).toBe(false);
  });
});

describe('nextManaAbilityToTap', () => {
  it('taps a source of the needed color even when another source is listed first', () => {
    expect(nextManaAbilityToTap(['{R}'], pool(), [FOREST, MOUNTAIN])).toBe(MOUNTAIN);
  });

  it('covers the colored symbol before the generic one', () => {
    expect(nextManaAbilityToTap(['{1}', '{R}'], pool(), [FOREST, MOUNTAIN])).toBe(MOUNTAIN);
  });

  it('taps any source for generic mana once the colors are covered', () => {
    expect(nextManaAbilityToTap(['{1}', '{R}'], pool({ red: 1 }), [FOREST])).toBe(FOREST);
  });

  it('taps a second source of the color when the cost needs two', () => {
    const secondMountain = source(5, { red: 1 });

    expect(nextManaAbilityToTap(['{R}', '{R}'], pool({ red: 1 }), [FOREST, secondMountain])).toBe(secondMountain);
  });

  it('pays a multicolor cost one color at a time', () => {
    const cost = ['{R}', '{W}'];

    expect(nextManaAbilityToTap(cost, pool(), [PLAINS, FOREST, MOUNTAIN])).toBe(MOUNTAIN);
    expect(nextManaAbilityToTap(cost, pool({ red: 1 }), [PLAINS, FOREST])).toBe(PLAINS);
    expect(nextManaAbilityToTap(cost, pool({ red: 1, white: 1 }), [FOREST])).toBeUndefined();
  });

  it('picks the ability of a dual land that makes the needed color', () => {
    const whiteAbility = source(6, { white: 1 }, 0);
    const redAbility = source(6, { red: 1 }, 1);

    const next = nextManaAbilityToTap(['{R}'], pool(), [whiteAbility, redAbility]);

    expect(next).toBe(redAbility);
    expect(next?.abilityIndex).toBe(1);
  });

  it('taps a source of either half for a hybrid symbol', () => {
    expect(nextManaAbilityToTap(['{R/W}'], pool(), [FOREST, PLAINS])).toBe(PLAINS);
  });

  it('taps a colorless source for {C} and not for a colored symbol', () => {
    expect(nextManaAbilityToTap(['{C}'], pool(), [FOREST, WASTES])).toBe(WASTES);
    expect(nextManaAbilityToTap(['{G}'], pool(), [WASTES])).toBeUndefined();
  });

  it('returns undefined when the pool already pays the cost', () => {
    expect(nextManaAbilityToTap(['{1}', '{R}'], pool({ red: 2 }), [FOREST, MOUNTAIN])).toBeUndefined();
  });

  it('returns undefined when no source makes the needed color', () => {
    expect(nextManaAbilityToTap(['{1}', '{R}'], pool(), [FOREST, PLAINS])).toBeUndefined();
  });

  it('returns undefined when there are no sources left', () => {
    expect(nextManaAbilityToTap(['{2}'], pool({ green: 1 }), [])).toBeUndefined();
  });

  it('ignores an action that reports no produced mana', () => {
    const unknown: LegalAction = { actionType: LegalActionType.ACTIVATE_MANA_ABILITY, objectId: 9 };

    expect(nextManaAbilityToTap(['{1}'], pool(), [unknown, FOREST])).toBe(FOREST);
  });
});
