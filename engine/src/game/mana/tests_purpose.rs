use super::*;

const CREATURE_SPELL: SpendPurpose = SpendPurpose::Spell {
    is_creature: true,
    is_colorless_eldrazi: false,
    is_legendary: false,
    creature_types: Vec::new(),
};
const SORCERY: SpendPurpose = SpendPurpose::Spell {
    is_creature: false,
    is_colorless_eldrazi: false,
    is_legendary: false,
    creature_types: Vec::new(),
};
const ELDRAZI_SPELL: SpendPurpose = SpendPurpose::Spell {
    is_creature: true,
    is_colorless_eldrazi: true,
    is_legendary: false,
    creature_types: Vec::new(),
};
const ELDRAZI_ABILITY: SpendPurpose = SpendPurpose::Ability {
    of_colorless_eldrazi: true,
    of_land: false,
    creature_types: Vec::new(),
};
const OTHER_ABILITY: SpendPurpose = SpendPurpose::Ability {
    of_colorless_eldrazi: false,
    of_land: false,
    creature_types: Vec::new(),
};

fn one(mana_type: ManaType) -> (ManaCost, Vec<SymbolPayment>) {
    let symbol = match mana_type {
        ManaType::Colorless => ManaSymbol::Colorless,
        ManaType::Red => ManaSymbol::Colored(Color::Red),
        other => panic!("no test cost for {other:?}"),
    };
    let payment = SymbolPayment {
        paid_with: vec![mana_type],
    };
    (
        ManaCost {
            symbols: vec![symbol],
        },
        vec![payment],
    )
}

fn pool_with(mana_type: ManaType, restriction: ManaRestriction) -> ManaPool {
    let mut pool = ManaPool::default();
    pool.add_restricted(mana_type, 1, restriction);
    pool
}

#[test]
fn creature_spell_mana_pays_only_for_a_creature_spell() {
    let pool = pool_with(ManaType::Red, ManaRestriction::CreatureSpell);

    assert_eq!(pool.available_for(ManaType::Red, &CREATURE_SPELL), 1);
    assert_eq!(pool.available_for(ManaType::Red, &SORCERY), 0);
    assert_eq!(pool.available_for(ManaType::Red, &OTHER_ABILITY), 0);
    assert_eq!(pool.available(ManaType::Red), 0);
}

#[test]
fn eldrazi_mana_pays_for_a_colorless_eldrazi_spell_or_ability() {
    let pool = pool_with(ManaType::Colorless, ManaRestriction::EldraziSpellOrAbility);

    assert_eq!(pool.available_for(ManaType::Colorless, &ELDRAZI_SPELL), 1);
    assert_eq!(pool.available_for(ManaType::Colorless, &ELDRAZI_ABILITY), 1);
    assert_eq!(pool.available_for(ManaType::Colorless, &CREATURE_SPELL), 0);
    assert_eq!(pool.available_for(ManaType::Colorless, &OTHER_ABILITY), 0);
}

#[test]
fn mana_with_a_haste_rider_pays_for_anything() {
    let pool = pool_with(ManaType::Red, ManaRestriction::HasteForCreatureSpell);

    for purpose in [CREATURE_SPELL, SORCERY, OTHER_ABILITY, SpendPurpose::Other] {
        assert_eq!(pool.available_for(ManaType::Red, &purpose), 1);
    }
    assert_eq!(pool.available(ManaType::Red), 1);
}

#[test]
fn try_pay_leaves_mana_with_a_limit_in_the_pool() {
    let mut pool = pool_with(ManaType::Red, ManaRestriction::CreatureSpell);
    let (cost, payment) = one(ManaType::Red);

    assert_eq!(
        pool.try_pay(&cost, &payment),
        Err(PaymentError::InsufficientMana)
    );
    assert_eq!(pool.red.restricted[0].amount, 1);
}

#[test]
fn mana_meant_for_the_purpose_is_spent_before_unrestricted_mana() {
    let mut pool = pool_with(ManaType::Colorless, ManaRestriction::EldraziSpellOrAbility);
    pool.add(ManaType::Colorless, 1);
    let (cost, payment) = one(ManaType::Colorless);

    let spent = pool.try_pay_for(&cost, &payment, &ELDRAZI_SPELL).unwrap();

    assert_eq!(spent, [ManaRestriction::EldraziSpellOrAbility]);
    assert_eq!(pool.colorless.unrestricted, 1);
    assert_eq!(pool.colorless.restricted[0].amount, 0);
}

#[test]
fn mana_with_a_rider_that_does_not_apply_is_spent_after_unrestricted_mana() {
    let mut pool = pool_with(ManaType::Red, ManaRestriction::HasteForCreatureSpell);
    pool.add(ManaType::Red, 1);
    let (cost, payment) = one(ManaType::Red);

    let first = pool.try_pay_for(&cost, &payment, &SORCERY).unwrap();
    let second = pool.try_pay_for(&cost, &payment, &SORCERY).unwrap();

    assert!(first.is_empty());
    assert_eq!(second, [ManaRestriction::HasteForCreatureSpell]);
    assert!(pool.try_pay_for(&cost, &payment, &SORCERY).is_err());
}

#[test]
fn the_haste_rider_applies_only_to_a_creature_spell() {
    let rider = ManaRestriction::HasteForCreatureSpell;

    assert!(rider.grants_haste(&CREATURE_SPELL));
    assert!(!rider.grants_haste(&SORCERY));
    assert!(!rider.grants_haste(&OTHER_ABILITY));
    assert!(!ManaRestriction::CreatureSpell.grants_haste(&CREATURE_SPELL));
}

#[test]
fn a_failed_payment_puts_restricted_mana_back() {
    let mut pool = pool_with(ManaType::Red, ManaRestriction::HasteForCreatureSpell);
    let before = pool.clone();
    let cost = ManaCost {
        symbols: vec![ManaSymbol::Generic(2)],
    };
    let payment = [SymbolPayment {
        paid_with: vec![ManaType::Red, ManaType::Red],
    }];

    assert_eq!(
        pool.try_pay_for(&cost, &payment, &CREATURE_SPELL),
        Err(PaymentError::InsufficientMana)
    );
    assert_eq!(pool, before);
}
