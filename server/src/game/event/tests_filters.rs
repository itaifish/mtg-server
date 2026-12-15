use std::collections::BTreeSet;

use super::{card_matches_filters, object_matches_filters, FILTERED_PLAYERS};
use crate::game::ability::{Abilities, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId, Supertype};
use crate::game::continuous::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::effect::extended::{ExtendedCondition, ExtendedFilter};
use crate::game::effect::{Condition, ControllerFilter, Filter, Selector};
use crate::game::mana::{Color, ManaCost, ManaSymbol, ManaType};
use crate::game::stack::SpellTarget;
use crate::game::state::tests_helper::{add_creature, add_object, two_player_game};
use crate::game::state::{AttackTarget, AttackerInfo, CombatState, GameState};
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const BOB: &str = "bob";

fn extended(filter: ExtendedFilter) -> Filter {
    Filter::Extended(filter)
}

fn not(filter: Filter) -> Filter {
    extended(ExtendedFilter::Not(Box::new(filter)))
}

fn land(state: &mut GameState, owner: &str) -> ObjectId {
    let definition = CardDefinition {
        card_types: vec![CardType::Land],
        ..Default::default()
    };
    let id = add_object(state, owner, definition);
    state.battlefield.insert(id);
    id
}

/// "Target land becomes a 3/3 creature until end of turn."
fn animate(state: &mut GameState, land: ObjectId) {
    state.add_continuous_effect(ContinuousEffect::new(
        land,
        Layer::Type,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(land),
        Modification::AddTypes {
            card_types: vec![CardType::Creature],
            subtypes: vec![],
            supertypes: vec![],
        },
    ));
    state.add_continuous_effect(ContinuousEffect::new(
        land,
        Layer::PowerToughnessB,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(land),
        Modification::SetPT {
            power: 3,
            toughness: 3,
        },
    ));
}

#[test]
fn a_printed_card_matches_the_extended_filters() {
    let wall = CardDefinition {
        card_types: vec![CardType::Artifact, CardType::Creature],
        supertypes: vec![Supertype::Legendary],
        mana_cost: Some(ManaCost {
            symbols: vec![ManaSymbol::Generic(3)],
        }),
        abilities: Abilities {
            activated: [(
                ZoneType::Battlefield,
                vec![ActivatedAbility::tap_for(ManaType::Colorless)],
            )]
            .into(),
            ..Default::default()
        },
        ..Default::default()
    };

    let matching = [
        extended(ExtendedFilter::CardType(CardType::Artifact)),
        extended(ExtendedFilter::Supertype(Supertype::Legendary)),
        extended(ExtendedFilter::ProducesMana(ManaType::Colorless)),
        not(extended(ExtendedFilter::Colored)),
        Filter::ManaValueLessOrEqual(3),
    ];
    let failing = [
        extended(ExtendedFilter::Colored),
        extended(ExtendedFilter::ProducesMana(ManaType::Red)),
        extended(ExtendedFilter::Attacking),
        extended(ExtendedFilter::ManaValueAtMostX),
        Filter::ManaValueLessOrEqual(2),
    ];
    for filter in matching {
        assert!(
            card_matches_filters(&wall, std::slice::from_ref(&filter)),
            "{filter:?}"
        );
    }
    for filter in failing {
        assert!(
            !card_matches_filters(&wall, std::slice::from_ref(&filter)),
            "{filter:?}"
        );
    }
}

#[test]
fn an_object_with_no_mana_cost_has_mana_value_zero() {
    let token = CardDefinition::default();

    assert!(card_matches_filters(
        &token,
        &[Filter::ManaValueLessOrEqual(0)]
    ));
}

#[test]
fn a_permanent_matches_filters_by_its_characteristics_after_effects() {
    let mut state = two_player_game();
    let land = land(&mut state, ALICE);
    let is_big_creature = [
        extended(ExtendedFilter::CardType(CardType::Creature)),
        Filter::PowerGreaterOrEqual(3),
    ];
    assert!(!object_matches_filters(&state, land, &is_big_creature));

    animate(&mut state, land);
    state.add_continuous_effect(ContinuousEffect::new(
        land,
        Layer::Color,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(land),
        Modification::SetColors(vec![Color::Green]),
    ));

    assert!(object_matches_filters(&state, land, &is_big_creature));
    assert!(object_matches_filters(
        &state,
        land,
        &[Filter::HasColor(Color::Green)]
    ));
}

#[test]
fn the_attacking_filter_reads_the_combat() {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    let other = add_creature(&mut state, ALICE, 2, 2);
    state.combat = Some(CombatState {
        attackers: vec![AttackerInfo {
            object_id: attacker,
            target: AttackTarget::Player(BOB.into()),
        }],
        blockers: vec![],
        blockers_declared: false,
        dealt_first_strike: BTreeSet::new(),
    });
    let attacking = [extended(ExtendedFilter::Attacking)];

    assert!(object_matches_filters(&state, attacker, &attacking));
    assert!(!object_matches_filters(&state, other, &attacking));
}

#[test]
fn a_creature_selector_counts_a_land_that_became_a_creature() {
    let mut state = two_player_game();
    let land = land(&mut state, ALICE);
    let creatures = Selector::Creatures {
        controller: ControllerFilter::You,
        filters: vec![],
    };
    assert_eq!(state.select(&creatures, ALICE), Ok(vec![]));

    animate(&mut state, land);

    assert_eq!(
        state.select(&creatures, ALICE),
        Ok(vec![SpellTarget::Object(land)])
    );
}

#[test]
fn a_player_selector_with_filters_is_not_supported() {
    let state = two_player_game();
    let selector = Selector::Players {
        filters: vec![Filter::PowerLessOrEqual(1)],
    };

    assert_eq!(state.select(&selector, ALICE), Err(FILTERED_PLAYERS));
}

#[test]
fn the_extended_conditions_read_the_turn_and_the_hand() {
    let mut state = two_player_game();
    let gained = Condition::Extended(ExtendedCondition::GainedLifeThisTurn);
    let hand_empty = Condition::Extended(ExtendedCondition::HandEmpty);
    let has_cards = Condition::Extended(ExtendedCondition::Not(Box::new(hand_empty.clone())));

    assert_eq!(state.condition_holds(&gained, ALICE), Ok(false));
    assert_eq!(state.condition_holds(&hand_empty, ALICE), Ok(true));
    assert_eq!(state.condition_holds(&has_cards, ALICE), Ok(false));

    state.gain_life(ALICE, 1);
    let card = add_object(&mut state, ALICE, CardDefinition::default());
    state.player_zones.get_mut(ALICE).unwrap().hand.insert(card);

    assert_eq!(state.condition_holds(&gained, ALICE), Ok(true));
    assert_eq!(state.condition_holds(&gained, BOB), Ok(false));
    assert_eq!(state.condition_holds(&hand_empty, ALICE), Ok(false));
    assert_eq!(state.condition_holds(&has_cards, ALICE), Ok(true));
}
