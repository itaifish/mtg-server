import { describe, it, expect } from 'vitest';
import {
  availableFor,
  buildManaPayment,
  canPayManaCost,
  lifeCost,
  maxX,
  nextManaAbilityToTap,
  phyrexianSymbolCount,
  poolWithSources,
  slotTotal,
  UNNAMED_PURPOSE,
  xSymbolCount,
} from '../manaPayment';
import type { SpendPurpose } from '../manaPayment';
import { LegalActionType, ManaType } from '@/types/enums';
import { ManaRestriction } from '@/types/models';
import type { LegalAction, ManaPoolInfo, ManaPoolSlotInfo } from '@/types/models';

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

const TEMPLE_MANA = 2;

/** The pool after Eldrazi Temple's second ability: {C}{C} for colorless Eldrazi only. */
function templePool(): ManaPoolInfo {
  return {
    ...pool(),
    colorless: {
      unrestricted: 0,
      restricted: [{ amount: TEMPLE_MANA, restriction: ManaRestriction.ELDRAZI_SPELL_OR_ABILITY }],
    },
  };
}

const ELDRAZI_SPELL: SpendPurpose = { isCreatureSpell: true, isColorlessEldrazi: true, isLegendarySpell: false, isLandAbility: false };
const OTHER_CREATURE_SPELL: SpendPurpose = { isCreatureSpell: true, isColorlessEldrazi: false, isLegendarySpell: false, isLandAbility: false };
/** Thought-Knot Seer. */
const THOUGHT_KNOT_SEER = ['{3}', '{C}'];
/** Chalice of the Void. */
const CHALICE = ['{X}', '{X}'];
/** Dismember. */
const DISMEMBER = ['{1}', '{B/P}', '{B/P}'];

function source(objectId: number, produced: ManaPoolInfo, abilityIndex = 0): LegalAction {
  return {
    actionType: LegalActionType.ACTIVATE_MANA_ABILITY,
    objectId,
    abilityIndex,
    manaProduced: produced,
  };
}

const TEMPLE_ID = 7;
const TEMPLE_PLAIN = source(TEMPLE_ID, pool({ colorless: 1 }), 0);
const TEMPLE_RESTRICTED = source(TEMPLE_ID, templePool(), 1);
const WASTES = source(8, pool({ colorless: 1 }));

describe('X costs', () => {
  it('pays each {X} with the announced X', () => {
    const payment = buildManaPayment(CHALICE, pool({ colorless: 6 }), { x: 3 });

    expect(payment).toEqual([
      { paidWith: [ManaType.COLORLESS, ManaType.COLORLESS, ManaType.COLORLESS] },
      { paidWith: [ManaType.COLORLESS, ManaType.COLORLESS, ManaType.COLORLESS] },
    ]);
  });

  it('cannot pay an X the pool does not cover', () => {
    expect(canPayManaCost(CHALICE, pool({ colorless: 5 }), { x: 3 })).toBe(false);
    expect(canPayManaCost(CHALICE, pool({ colorless: 6 }), { x: 3 })).toBe(true);
  });

  it('bounds X by the mana left after the rest of the cost', () => {
    expect(maxX(['{X}', '{W}'], pool({ white: 1, red: 3 }))).toBe(3);
    expect(maxX(CHALICE, pool({ colorless: 5 }))).toBe(2);
  });

  it('is 0 when the cost has no {X} or the pool cannot pay the rest', () => {
    expect(maxX(['{R}'], pool({ red: 4 }))).toBe(0);
    expect(maxX(['{X}', '{W}'], pool({ red: 4 }))).toBe(0);
  });

  it('counts the {X} symbols of a cost', () => {
    expect(xSymbolCount(CHALICE)).toBe(2);
    expect(xSymbolCount(['{X}', '{C}', '{C}'])).toBe(1);
    expect(xSymbolCount(['{2}'])).toBe(0);
  });

  it('taps a source for the mana that X needs', () => {
    expect(nextManaAbilityToTap(['{X}'], pool(), [WASTES], { x: 1 })).toBe(WASTES);
    expect(nextManaAbilityToTap(['{X}'], pool({ red: 1 }), [WASTES], { x: 1 })).toBeUndefined();
  });

  it('counts each untapped permanent once when it adds sources to the pool', () => {
    const withSources = poolWithSources(pool({ red: 1 }), [TEMPLE_PLAIN, TEMPLE_RESTRICTED, WASTES]);

    expect(withSources.red.unrestricted).toBe(1);
    expect(withSources.colorless.unrestricted).toBe(2);
    expect(withSources.colorless.restricted).toBeUndefined();
  });
});

describe('Phyrexian costs', () => {
  it('pays a Phyrexian symbol chosen for life with no mana', () => {
    expect(buildManaPayment(DISMEMBER, pool({ red: 1 }), { phyrexianLife: 2 })).toEqual([
      { paidWith: [ManaType.RED] },
      { paidWith: [] },
      { paidWith: [] },
    ]);
  });

  it('pays the first Phyrexian symbols with life and the rest with mana', () => {
    expect(buildManaPayment(DISMEMBER, pool({ black: 1, red: 1 }), { phyrexianLife: 1 })).toEqual([
      { paidWith: [ManaType.RED] },
      { paidWith: [] },
      { paidWith: [ManaType.BLACK] },
    ]);
  });

  it('lets Dismember be cast with no black mana when life pays', () => {
    expect(canPayManaCost(DISMEMBER, pool({ red: 1 }))).toBe(false);
    expect(canPayManaCost(DISMEMBER, pool({ red: 1 }), { phyrexianLife: 2, lifeTotal: 20 })).toBe(true);
  });

  it('pays a hybrid Phyrexian symbol with life', () => {
    expect(buildManaPayment(['{G/W/P}'], pool(), { phyrexianLife: 1 })).toEqual([{ paidWith: [] }]);
  });

  it('cannot pay more life than the player has', () => {
    expect(canPayManaCost(DISMEMBER, pool({ red: 1 }), { phyrexianLife: 2, lifeTotal: 3 })).toBe(false);
    expect(canPayManaCost(DISMEMBER, pool({ red: 1 }), { phyrexianLife: 2, lifeTotal: 4 })).toBe(true);
  });

  it('costs 2 life for each symbol paid with life', () => {
    expect(phyrexianSymbolCount(DISMEMBER)).toBe(2);
    expect(lifeCost(DISMEMBER, { phyrexianLife: 1 })).toBe(2);
    expect(lifeCost(DISMEMBER, { phyrexianLife: 2 })).toBe(4);
    expect(lifeCost(DISMEMBER, { phyrexianLife: 5 })).toBe(4);
    expect(lifeCost(['{R}'], { phyrexianLife: 1 })).toBe(0);
  });
});

describe('restricted mana', () => {
  it('pays for an Eldrazi spell with Eldrazi Temple mana alone', () => {
    const fullTemple = templePool();
    fullTemple.colorless.restricted![0].amount = 4;

    expect(canPayManaCost(THOUGHT_KNOT_SEER, fullTemple, { purpose: ELDRAZI_SPELL })).toBe(true);
    expect(buildManaPayment(THOUGHT_KNOT_SEER, fullTemple, { purpose: ELDRAZI_SPELL })).toEqual([
      { paidWith: [ManaType.COLORLESS, ManaType.COLORLESS, ManaType.COLORLESS] },
      { paidWith: [ManaType.COLORLESS] },
    ]);
  });

  it('does not pay for other spells with Eldrazi Temple mana', () => {
    expect(canPayManaCost(['{2}'], templePool())).toBe(false);
    expect(canPayManaCost(['{2}'], templePool(), { purpose: OTHER_CREATURE_SPELL })).toBe(false);
    expect(canPayManaCost(['{2}'], templePool(), { purpose: ELDRAZI_SPELL })).toBe(true);
  });

  it('pays for a creature spell with creature-only mana', () => {
    const ziggurat: ManaPoolInfo = {
      ...pool(),
      red: { unrestricted: 0, restricted: [{ amount: 1, restriction: ManaRestriction.CREATURE_SPELL }] },
    };

    expect(canPayManaCost(['{R}'], ziggurat, { purpose: OTHER_CREATURE_SPELL })).toBe(true);
    expect(canPayManaCost(['{R}'], ziggurat)).toBe(false);
  });

  it('pays for nothing with a restriction this client does not know', () => {
    const slot: ManaPoolSlotInfo = { unrestricted: 1, restricted: [{ amount: 3, restriction: 'Snow' }] };

    expect(availableFor(slot, ELDRAZI_SPELL)).toBe(1);
    expect(slotTotal(slot)).toBe(4);
  });

  it('taps the restricted Temple ability for an Eldrazi spell, which makes more mana', () => {
    const abilities = [TEMPLE_PLAIN, TEMPLE_RESTRICTED, WASTES, source(9, pool({ red: 1 }))];

    expect(nextManaAbilityToTap(THOUGHT_KNOT_SEER, pool(), abilities, { purpose: ELDRAZI_SPELL })).toBe(
      TEMPLE_RESTRICTED,
    );
    expect(nextManaAbilityToTap(['{2}'], pool(), [TEMPLE_RESTRICTED], { purpose: UNNAMED_PURPOSE })).toBeUndefined();
  });

  it('bounds X with Temple mana only for an Eldrazi spell', () => {
    expect(maxX(['{X}'], templePool(), { purpose: ELDRAZI_SPELL })).toBe(TEMPLE_MANA);
    expect(maxX(['{X}'], templePool())).toBe(0);
  });
});
