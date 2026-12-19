use super::*;

const LEGENDARY_SPELL: SpendPurpose = SpendPurpose::Spell {
    is_creature: true,
    is_colorless_eldrazi: false,
    is_legendary: true,
    creature_types: Vec::new(),
};
const PLAIN_SPELL: SpendPurpose = SpendPurpose::Spell {
    is_creature: true,
    is_colorless_eldrazi: false,
    is_legendary: false,
    creature_types: Vec::new(),
};
const ABILITY: SpendPurpose = SpendPurpose::Ability {
    of_colorless_eldrazi: false,
    of_land: false,
    creature_types: Vec::new(),
};

// CR 106.6: "Spend this mana only to cast a legendary spell".
#[test]
fn legendary_mana_pays_only_for_a_legendary_spell() {
    let restriction = ManaRestriction::LegendarySpell;

    assert!(restriction.allows(&LEGENDARY_SPELL));
    assert!(!restriction.allows(&PLAIN_SPELL));
    assert!(!restriction.allows(&ABILITY));
    assert!(!restriction.allows(&SpendPurpose::Other));
}

// CR 106.6: "and that spell can't be countered".
#[test]
fn legendary_mana_makes_the_legendary_spell_uncounterable() {
    let restriction = ManaRestriction::LegendarySpell;

    assert!(restriction.makes_uncounterable(&LEGENDARY_SPELL));
    assert!(!restriction.makes_uncounterable(&PLAIN_SPELL));
    assert!(!restriction.grants_haste(&LEGENDARY_SPELL));
    assert!(!ManaRestriction::CreatureSpell.makes_uncounterable(&LEGENDARY_SPELL));
}

#[test]
fn a_pool_spends_legendary_mana_on_a_legendary_spell_before_other_mana() {
    let mut pool = ManaPool::default();
    pool.add(ManaType::Green, 1);
    pool.add_restricted(ManaType::Green, 1, ManaRestriction::LegendarySpell);
    let cost = ManaCost {
        symbols: vec![ManaSymbol::Colored(Color::Green)],
    };
    let payment = [SymbolPayment {
        paid_with: vec![ManaType::Green],
    }];

    let spent = pool.try_pay_for(&cost, &payment, &LEGENDARY_SPELL).unwrap();

    assert_eq!(spent, vec![ManaRestriction::LegendarySpell]);
    assert_eq!(pool.available(ManaType::Green), 1);
}
