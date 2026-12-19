use super::*;
use crate::game::effect::{Condition, Effect, PlayerSpec, Value};

#[test]
fn mana_of_any_color_offers_one_ability_per_color() {
    let abilities = ActivatedAbility::mana_of_any_color(&[AbilityCost::SacrificeSelf]);
    assert_eq!(abilities.len(), COLORS.len());
    for ability in &abilities {
        assert!(ability.is_mana_ability);
        assert_eq!(ability.costs, vec![AbilityCost::SacrificeSelf]);
        let AbilityEffect::AddMana(produced) = &ability.effect else {
            panic!("the ability adds mana");
        };
        assert_eq!(produced.len(), 1);
        assert_eq!(produced[0].amount, 1);
        assert!(produced[0].restriction.is_none());
    }
}

#[test]
fn a_loyalty_ability_carries_its_loyalty_cost() {
    let plus = ActivatedAbility::loyalty(
        2,
        Effect::GainLife {
            amount: Value::Constant(1),
            player: PlayerSpec::Controller,
        },
    );
    assert!(plus.is_loyalty_ability());
    assert!(plus.is_sorcery_speed());
    assert_eq!(plus.costs, vec![AbilityCost::Loyalty(2)]);

    let minus = ActivatedAbility::loyalty(
        -3,
        Effect::GainLife {
            amount: Value::Constant(1),
            player: PlayerSpec::Controller,
        },
    );
    assert_eq!(minus.costs, vec![AbilityCost::Loyalty(-3)]);
}

#[test]
fn a_conditional_mana_ability_adds_base_and_bonus_mana() {
    let ability = ActivatedAbility::mana_conditional(
        vec![AbilityCost::TapSelf],
        vec![ManaProduction::new(ManaType::Colorless, 1)],
        vec![ManaProduction::new(ManaType::Colorless, 2)],
        Condition::ControlsAll(vec![]),
    );
    assert!(ability.is_mana_ability);
    assert!(matches!(
        ability.effect,
        AbilityEffect::AddManaConditional { .. }
    ));
}
