use super::super::builders::{any_target, chosen, cost, on_battlefield, FIRST_TARGET, R};
use super::texts::{BARBARIAN_RING_ID, BARBARIAN_RING_TEXT, SEAL_OF_FIRE_ID, SEAL_OF_FIRE_TEXT};
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::extended::{ExtendedCondition, ExtendedEffect};
use crate::game::effect::{Condition, Effect, PlayerSpec, Value};
use crate::game::mana::{Color, ManaProduction, ManaType};

const SEAL_DAMAGE: u32 = 2;
const RING_DAMAGE: u32 = 2;
const RING_SELF_DAMAGE: u32 = 1;
const RING_MANA: u32 = 1;
/// CR 207.2c: threshold counts seven or more cards in the graveyard.
const THRESHOLD: u32 = 7;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![seal_of_fire(), barbarian_ring()]
}

fn deal(amount: u32) -> Effect {
    Effect::DealDamage {
        amount: Value::Constant(amount),
        target: chosen(FIRST_TARGET, any_target()),
    }
}

/// CR 608.2h: the sacrificed enchantment is the source of the damage.
fn seal_of_fire() -> CardDefinition {
    let burn = ActivatedAbility::on_stack(vec![AbilityCost::SacrificeSelf], deal(SEAL_DAMAGE));
    CardDefinition {
        name: "Seal of Fire".into(),
        oracle_id: SEAL_OF_FIRE_ID.into(),
        mana_cost: Some(cost(&[R])),
        colors: vec![Color::Red],
        card_types: vec![CardType::Enchantment],
        rules_text: SEAL_OF_FIRE_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(vec![burn]),
            ..Default::default()
        },
        ..Default::default()
    }
}

/// CR 605.1a: the mana ability deals its damage as it resolves.
/// CR 602.5: the threshold ability can be activated only with seven or
/// more cards in its controller's graveyard.
fn barbarian_ring() -> CardDefinition {
    let mana = ActivatedAbility::mana_with_effect(
        vec![AbilityCost::TapSelf],
        vec![ManaProduction::new(ManaType::Red, RING_MANA)],
        ExtendedEffect::DamagePlayers {
            amount: Value::Constant(RING_SELF_DAMAGE),
            player: PlayerSpec::Controller,
        }
        .into(),
    );
    let threshold = ActivatedAbility::on_stack(
        vec![
            AbilityCost::Mana(cost(&[R])),
            AbilityCost::TapSelf,
            AbilityCost::SacrificeSelf,
        ],
        deal(RING_DAMAGE),
    )
    .only_if(Condition::Extended(
        ExtendedCondition::CardsInGraveyardAtLeast(THRESHOLD),
    ));
    CardDefinition {
        name: "Barbarian Ring".into(),
        oracle_id: BARBARIAN_RING_ID.into(),
        card_types: vec![CardType::Land],
        rules_text: BARBARIAN_RING_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(vec![mana, threshold]),
            ..Default::default()
        },
        ..Default::default()
    }
}
