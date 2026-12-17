import { describe, expect, it } from 'vitest';
import { nextManaAbilityToTap, nextManaAbilityToTapForConvoke } from '../manaPayment';
import { LegalActionType } from '@/types/enums';
import type { AbilityCostInfo, LegalAction, ManaPoolInfo } from '@/types/models';

const TAP = { kind: 'TAP', description: 'Tap this permanent' } as const;
const SACRIFICE_FOOD = { kind: 'SACRIFICE', amount: 1, description: 'Sacrifice a Food' } as const;
const PAY_LIFE = { kind: 'PAY_LIFE', amount: 1, description: 'Pay 1 life' } as const;

function pool(amounts: Partial<Record<keyof ManaPoolInfo, number>> = {}): ManaPoolInfo {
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

function source(
  objectId: number,
  produced: Partial<Record<keyof ManaPoolInfo, number>>,
  costs: AbilityCostInfo[] = [TAP],
): LegalAction {
  return {
    actionType: LegalActionType.ACTIVATE_MANA_ABILITY,
    objectId,
    abilityIndex: 0,
    manaProduced: pool(produced),
    costs,
  };
}

const MOUNTAIN = source(1, { red: 1 });
const FOREST = source(2, { green: 1 });
const GOOSE_RED = source(3, { red: 1 }, [TAP, SACRIFICE_FOOD]);
const TWO_RED_GOOSE = source(4, { red: 2 }, [TAP, SACRIFICE_FOOD]);
const CITY_OF_BRASS = source(5, { red: 1 }, [TAP, PAY_LIFE]);

const EMPTY = pool();
const R = ['{R}'];
const ONE_RED = ['{1}', '{R}'];

describe('auto-tap avoids spending permanents', () => {
  it('taps a land that only taps before a Gilded Goose', () => {
    expect(nextManaAbilityToTap(R, EMPTY, [GOOSE_RED, MOUNTAIN])).toBe(MOUNTAIN);
  });

  it('gives up the Goose only when no tap-only source pays', () => {
    expect(nextManaAbilityToTap(R, EMPTY, [GOOSE_RED])).toBe(GOOSE_RED);
  });

  it('prefers a source with another cost over sacrificing a permanent', () => {
    expect(nextManaAbilityToTap(R, EMPTY, [GOOSE_RED, CITY_OF_BRASS])).toBe(CITY_OF_BRASS);
  });

  it('uses two tap-only sources instead of one Goose that makes both mana', () => {
    const remaining = [TWO_RED_GOOSE, FOREST, MOUNTAIN];
    const first = nextManaAbilityToTap(ONE_RED, EMPTY, remaining);

    expect(first).toBe(MOUNTAIN);
    const afterFirst = remaining.filter((ability) => ability !== first);
    expect(nextManaAbilityToTap(ONE_RED, pool({ red: 1 }), afterFirst)).toBe(FOREST);
  });

  it('prefers a tap-only source for the convoke planner', () => {
    expect(nextManaAbilityToTapForConvoke(R, EMPTY, [GOOSE_RED, MOUNTAIN], [])).toBe(MOUNTAIN);
  });
});
