import { describe, expect, it } from 'vitest';
import { spendPurposeFor } from '../castPurpose';
import type { PurposeCard } from '../castPurpose';
import type { CardOracle } from '../useCardOracle';

const GRIST: PurposeCard = { cardTypes: ['Planeswalker'], manaCost: ['{1}', '{B}', '{G}'] };
const GRIST_ORACLE: CardOracle = {
  name: 'Grist, the Hunger Tide',
  typeLine: 'Legendary Planeswalker \u2014 Grist',
  oracleText: "As long as Grist isn't on the battlefield, it's a 1/1 Insect creature in addition to its other types.\n"
    + '+1: Create a 1/1 black and green Insect creature token, then mill a card.',
};
const KARN: PurposeCard = { cardTypes: ['Planeswalker'], manaCost: ['{4}'] };
const KARN_ORACLE: CardOracle = {
  name: 'Karn, the Great Creator',
  typeLine: 'Legendary Planeswalker \u2014 Karn',
  oracleText: "Activated abilities of artifacts your opponents control can't be activated.\n"
    + '+1: Until your next turn, up to one target noncreature artifact becomes an artifact creature.',
};

describe('spendPurposeFor a card that its text makes a creature in hand', () => {
  it('counts Grist, the Hunger Tide as a creature spell', () => {
    expect(spendPurposeFor(GRIST, GRIST_ORACLE)).toEqual({
      isCreatureSpell: true,
      isColorlessEldrazi: false,
      isLegendarySpell: true,
      isLandAbility: false,
    });
  });

  it('counts Grist as printed until the card text loads', () => {
    expect(spendPurposeFor(GRIST, null).isCreatureSpell).toBe(false);
  });

  it('does not count a planeswalker whose text only names creatures', () => {
    expect(spendPurposeFor(KARN, KARN_ORACLE).isCreatureSpell).toBe(false);
  });
});
