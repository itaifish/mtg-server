use super::*;

const CREATURE_SPELL: SpendPurpose = SpendPurpose::Spell {
    is_creature: true,
    is_colorless_eldrazi: false,
    is_legendary: false,
    creature_types: Vec::new(),
};

fn one_red() -> (ManaCost, Vec<SymbolPayment>) {
    (
        ManaCost {
            symbols: vec![ManaSymbol::Colored(Color::Red)],
        },
        vec![SymbolPayment {
            paid_with: vec![ManaType::Red],
        }],
    )
}

#[test]
fn pool_is_empty_after_restricted_mana_is_spent() {
    let mut pool = ManaPool::default();
    pool.add_restricted(ManaType::Red, 1, ManaRestriction::CreatureSpell);
    let (cost, payments) = one_red();

    pool.try_pay_for(&cost, &payments, &CREATURE_SPELL).unwrap();

    assert!(pool.is_empty());
}

#[test]
fn pool_with_zero_amount_restricted_entry_is_empty() {
    let mut pool = ManaPool::default();
    pool.red.restricted.push(pool::RestrictedMana {
        amount: 0,
        restriction: ManaRestriction::CreatureSpell,
    });

    assert!(pool.is_empty());
}

#[test]
fn pool_with_restricted_mana_left_is_not_empty() {
    let mut pool = ManaPool::default();
    pool.add_restricted(ManaType::Red, 2, ManaRestriction::CreatureSpell);
    let (cost, payments) = one_red();

    pool.try_pay_for(&cost, &payments, &CREATURE_SPELL).unwrap();

    assert!(!pool.is_empty());
}
