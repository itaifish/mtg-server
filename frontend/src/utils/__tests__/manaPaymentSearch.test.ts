import { describe, it, expect } from 'vitest';
import { buildManaPayment, canPayManaCost, nextManaAbilityToTap } from '../manaPayment';
import type { SpendPurpose } from '../manaPayment';
import { LegalActionType, ManaType } from '@/types/enums';
import { ManaRestriction } from '@/types/models';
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

function ability(objectId: number, produced: ManaPoolInfo, abilityIndex = 0): LegalAction {
  return { actionType: LegalActionType.ACTIVATE_MANA_ABILITY, objectId, abilityIndex, manaProduced: produced };
}

function basic(objectId: number, produced: PoolAmounts): LegalAction {
  return ability(objectId, pool(produced));
}

/** The two abilities of a dual land, in the order the server lists them. */
function dual(objectId: number, first: keyof ManaPoolInfo, second: keyof ManaPoolInfo): LegalAction[] {
  return [ability(objectId, pool({ [first]: 1 }), 0), ability(objectId, pool({ [second]: 1 }), 1)];
}

/** Replays the auto-tap loop: taps the next ability until the pool pays or nothing helps. */
function autoTap(
  manaCost: string[],
  abilities: LegalAction[],
  purpose?: SpendPurpose,
): { tapped: LegalAction[]; pool: ManaPoolInfo } {
  let current = pool();
  let remaining = abilities;
  const tapped: LegalAction[] = [];
  for (let next = nextManaAbilityToTap(manaCost, current, remaining, { purpose });
    next;
    next = nextManaAbilityToTap(manaCost, current, remaining, { purpose })) {
    const tappedAbility = next;
    tapped.push(tappedAbility);
    const produced = tappedAbility.manaProduced!;
    current = Object.fromEntries(
      Object.entries(current).map(([slot, value]) => {
        const added = produced[slot as keyof ManaPoolInfo];
        return [slot, {
          unrestricted: value.unrestricted + added.unrestricted,
          restricted: [...(value.restricted ?? []), ...(added.restricted ?? [])],
        }];
      }),
    ) as unknown as ManaPoolInfo;
    remaining = remaining.filter((candidate) => candidate.objectId !== tappedAbility.objectId);
  }
  return { tapped, pool: current };
}

const SACRED_FOUNDRY_ID = 1;
const MOUNTAIN = basic(2, { red: 1 });
const ELDRAZI_SPELL: SpendPurpose = { isCreatureSpell: true, isColorlessEldrazi: true, isLegendarySpell: false, isLandAbility: false };

describe('auto-pay searches for a complete payment', () => {
  it('taps Mountain for R and Sacred Foundry for W when Foundry is listed first', () => {
    const [foundryRed, foundryWhite] = dual(SACRED_FOUNDRY_ID, 'red', 'white');
    const cost = ['{R}', '{W}'];

    const { tapped, pool: paid } = autoTap(cost, [foundryRed, foundryWhite, MOUNTAIN]);

    expect(tapped).toEqual([MOUNTAIN, foundryWhite]);
    expect(canPayManaCost(cost, paid)).toBe(true);
  });

  it('pays a three-color cost from three dual lands', () => {
    const cost = ['{R}', '{W}', '{U}'];
    const lands = [...dual(1, 'red', 'white'), ...dual(2, 'white', 'blue'), ...dual(3, 'blue', 'red')];

    const { tapped, pool: paid } = autoTap(cost, lands);

    expect(tapped).toHaveLength(3);
    expect(canPayManaCost(cost, paid)).toBe(true);
  });

  it('splits hybrid symbols so that both are paid', () => {
    const cost = ['{U/B}', '{W/U}'];

    expect(buildManaPayment(cost, pool({ blue: 1, white: 1 }))).toEqual([
      { paidWith: [ManaType.BLUE] },
      { paidWith: [ManaType.WHITE] },
    ]);
    const { tapped } = autoTap(cost, [basic(1, { blue: 1 }), basic(2, { black: 1 })]);
    expect(tapped).toHaveLength(2);
  });

  it('pays {2/W} with two generic mana so that a {W} keeps the only white', () => {
    const cost = ['{2/W}', '{W}'];

    expect(canPayManaCost(cost, pool({ white: 1, colorless: 2 }))).toBe(true);
    expect(buildManaPayment(cost, pool({ white: 1, colorless: 2 }))).toEqual([
      { paidWith: [ManaType.COLORLESS, ManaType.COLORLESS] },
      { paidWith: [ManaType.WHITE] },
    ]);
  });

  it('uses Eldrazi Temple restricted mana together with a colorless source', () => {
    const templeRestricted = ability(5, {
      ...pool(),
      colorless: { unrestricted: 0, restricted: [{ amount: 2, restriction: ManaRestriction.ELDRAZI_SPELL_OR_ABILITY }] },
    }, 1);
    const templePlain = ability(5, pool({ colorless: 1 }), 0);
    const wastes = basic(6, { colorless: 1 });
    const cost = ['{2}', '{C}'];

    const { tapped, pool: paid } = autoTap(cost, [templePlain, templeRestricted, wastes], ELDRAZI_SPELL);

    expect(tapped).toEqual([templeRestricted, wastes]);
    expect(canPayManaCost(cost, paid, { purpose: ELDRAZI_SPELL })).toBe(true);
    expect(nextManaAbilityToTap(cost, pool(), [templePlain, templeRestricted, wastes])).toBeUndefined();
  });

  it('reports an unpayable cost and taps nothing', () => {
    const [foundryRed, foundryWhite] = dual(SACRED_FOUNDRY_ID, 'red', 'white');

    expect(nextManaAbilityToTap(['{R}', '{W}'], pool(), [foundryRed, foundryWhite])).toBeUndefined();
    expect(nextManaAbilityToTap(['{G}', '{1}'], pool(), [MOUNTAIN, basic(3, { green: 1 })])).toBeDefined();
    expect(nextManaAbilityToTap(['{G}', '{1}'], pool(), [basic(3, { green: 1 })])).toBeUndefined();
  });

  it('leaves the dual land untapped when a basic land pays the same symbol', () => {
    const [foundryRed, foundryWhite] = dual(SACRED_FOUNDRY_ID, 'red', 'white');

    expect(nextManaAbilityToTap(['{R}'], pool(), [foundryRed, foundryWhite, MOUNTAIN])).toBe(MOUNTAIN);
  });
});

describe('symbols this client cannot pay', () => {
  it('treats {S} and unknown symbols as unpayable rather than free', () => {
    const lots = pool({ red: 5, colorless: 5 });

    expect(canPayManaCost(['{S}'], lots)).toBe(false);
    expect(canPayManaCost(['{1}', '{Q}'], lots)).toBe(false);
    expect(canPayManaCost(['Colored(Red)'], lots)).toBe(false);
    expect(nextManaAbilityToTap(['{S}'], pool(), [MOUNTAIN])).toBeUndefined();
  });

  it('still pays {0} and an empty cost', () => {
    expect(canPayManaCost(['{0}'], pool())).toBe(true);
    expect(canPayManaCost([], pool())).toBe(true);
  });
});
