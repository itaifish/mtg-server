use std::collections::HashMap;

use super::{
    AffectedFilter, AffectedSelector, ContinuousEffect, Duration, Layer, Modification,
    StaticContinuous,
};
use crate::game::ability::{Abilities, ActivatedAbility, StaticAbility, MOUNTAIN, PLAINS};
use crate::game::card::{CardDefinition, CardType, ObjectId, Supertype};
use crate::game::effect::ControllerFilter;
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::state::tests_helper::{add_creature, add_object, two_player_game};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const ELF: &str = "Elf";

fn creatures(controller: ControllerFilter) -> AffectedFilter {
    AffectedFilter {
        controller,
        card_types: vec![CardType::Creature],
        subtypes: vec![],
        supertypes: vec![],
        excluded_supertypes: vec![],
        exclude_source: false,
    }
}

fn with_statics(mut definition: CardDefinition, statics: Vec<StaticContinuous>) -> CardDefinition {
    definition.abilities.static_abilities = HashMap::from([(
        ZoneType::Battlefield,
        statics.into_iter().map(StaticAbility::from).collect(),
    )]);
    definition
}

fn enchantment(statics: Vec<StaticContinuous>) -> CardDefinition {
    with_statics(
        CardDefinition {
            name: "Test Enchantment".into(),
            card_types: vec![CardType::Enchantment],
            ..Default::default()
        },
        statics,
    )
}

/// "Creatures you control get +1/+1."
fn anthem() -> StaticContinuous {
    StaticContinuous {
        layer: Layer::PowerToughnessC,
        affected: AffectedSelector::Filter(creatures(ControllerFilter::You)),
        modification: Modification::ModifyPT {
            power: 1,
            toughness: 1,
        },
        condition: None,
    }
}

/// "Nonbasic lands are Mountains."
fn blood_moon() -> StaticContinuous {
    StaticContinuous {
        layer: Layer::Type,
        affected: AffectedSelector::Filter(AffectedFilter {
            controller: ControllerFilter::Any,
            card_types: vec![CardType::Land],
            subtypes: vec![],
            supertypes: vec![],
            excluded_supertypes: vec![Supertype::Basic],
            exclude_source: false,
        }),
        modification: Modification::SetLandTypes(vec![MOUNTAIN.into()]),
        condition: None,
    }
}

fn permanent(state: &mut GameState, owner: &str, definition: CardDefinition) -> ObjectId {
    let id = add_object(state, owner, definition);
    state.move_object(id, ZoneType::Battlefield);
    id
}

fn dual_land() -> CardDefinition {
    CardDefinition {
        name: "Test Dual".into(),
        card_types: vec![CardType::Land],
        subtypes: vec![PLAINS.into(), "Gate".into()],
        abilities: Abilities {
            activated: HashMap::from([(
                ZoneType::Battlefield,
                vec![ActivatedAbility::tap_for(ManaType::Colorless)],
            )]),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn power_toughness(state: &GameState, object_id: ObjectId) -> (Option<i32>, Option<i32>) {
    let card = state.effective_card(object_id).unwrap();
    (card.power, card.toughness)
}

#[test]
fn an_anthem_changes_the_creatures_of_its_controller_only() {
    let mut state = two_player_game();
    let mine = add_creature(&mut state, ALICE, 2, 2);
    let theirs = add_creature(&mut state, BOB, 2, 2);

    permanent(&mut state, ALICE, enchantment(vec![anthem()]));

    assert_eq!(power_toughness(&state, mine), (Some(3), Some(3)));
    assert_eq!(power_toughness(&state, theirs), (Some(2), Some(2)));
}

#[test]
fn a_static_effect_reaches_a_creature_that_enters_later() {
    let mut state = two_player_game();
    permanent(&mut state, ALICE, enchantment(vec![anthem()]));

    let late = add_creature(&mut state, ALICE, 1, 1);

    assert_eq!(power_toughness(&state, late), (Some(2), Some(2)));
}

#[test]
fn a_static_effect_ends_when_its_source_leaves_the_battlefield() {
    let mut state = two_player_game();
    let mine = add_creature(&mut state, ALICE, 2, 2);
    let source = permanent(&mut state, ALICE, enchantment(vec![anthem()]));

    state.move_object(source, ZoneType::Graveyard);

    assert_eq!(power_toughness(&state, mine), (Some(2), Some(2)));
    assert_eq!(state.continuous_effects.len(), 0);
}

#[test]
fn two_anthems_add_up() {
    let mut state = two_player_game();
    let mine = add_creature(&mut state, ALICE, 2, 2);

    permanent(&mut state, ALICE, enchantment(vec![anthem()]));
    permanent(&mut state, ALICE, enchantment(vec![anthem()]));

    assert_eq!(power_toughness(&state, mine), (Some(4), Some(4)));
}

#[test]
fn a_lord_changes_the_other_creatures_of_its_type() {
    let mut state = two_player_game();
    let elf = |name: &str| CardDefinition {
        name: name.into(),
        card_types: vec![CardType::Creature],
        subtypes: vec![ELF.into()],
        power: Some(1),
        toughness: Some(1),
        ..Default::default()
    };
    let other_elves = AffectedFilter {
        subtypes: vec![ELF.into()],
        exclude_source: true,
        ..creatures(ControllerFilter::You)
    };
    let lord_abilities = vec![
        StaticContinuous {
            layer: Layer::PowerToughnessC,
            affected: AffectedSelector::Filter(other_elves.clone()),
            modification: Modification::ModifyPT {
                power: 1,
                toughness: 1,
            },
            condition: None,
        },
        StaticContinuous {
            layer: Layer::Ability,
            affected: AffectedSelector::Filter(other_elves),
            modification: Modification::AddKeyword(Keyword::Trample),
            condition: None,
        },
    ];
    let follower = permanent(&mut state, ALICE, elf("Follower"));
    let bear = add_creature(&mut state, ALICE, 2, 2);

    let lord = permanent(&mut state, ALICE, with_statics(elf("Lord"), lord_abilities));

    assert_eq!(power_toughness(&state, follower), (Some(2), Some(2)));
    assert!(state.has_effective_keyword(follower, &Keyword::Trample));
    assert_eq!(power_toughness(&state, lord), (Some(1), Some(1)));
    assert!(!state.has_effective_keyword(lord, &Keyword::Trample));
    assert_eq!(power_toughness(&state, bear), (Some(2), Some(2)));
}

#[test]
fn an_aura_like_effect_changes_its_source_only() {
    let mut state = two_player_game();
    let grows = StaticContinuous {
        layer: Layer::PowerToughnessC,
        affected: AffectedSelector::Source,
        modification: Modification::ModifyPT {
            power: 2,
            toughness: 0,
        },
        condition: None,
    };
    let definition = CardDefinition {
        card_types: vec![CardType::Creature],
        power: Some(1),
        toughness: Some(1),
        ..Default::default()
    };
    let other = add_creature(&mut state, ALICE, 1, 1);

    let source = permanent(&mut state, ALICE, with_statics(definition, vec![grows]));

    assert_eq!(power_toughness(&state, source), (Some(3), Some(1)));
    assert_eq!(power_toughness(&state, other), (Some(1), Some(1)));
}

#[test]
fn nonbasic_lands_become_mountains_and_lose_their_abilities() {
    let mut state = two_player_game();
    let dual = permanent(&mut state, BOB, dual_land());
    let basic = permanent(
        &mut state,
        BOB,
        CardDefinition {
            card_types: vec![CardType::Land],
            subtypes: vec![PLAINS.into()],
            supertypes: vec![Supertype::Basic],
            ..Default::default()
        },
    );

    permanent(&mut state, ALICE, enchantment(vec![blood_moon()]));

    // CR 305.7: the land types are replaced, and the land has the mana
    // ability of a Mountain only.
    let land = state.effective_card(dual).unwrap();
    assert_eq!(land.subtypes, [MOUNTAIN]);
    assert_eq!(land.card_types, [CardType::Land]);
    let abilities = land.activated_abilities(ZoneType::Battlefield);
    assert_eq!(abilities.len(), 1);
    assert_eq!(state.effective_card(basic).unwrap().subtypes, [PLAINS]);
}

#[test]
fn a_land_creature_keeps_its_creature_type_as_a_mountain() {
    let mut state = two_player_game();
    let dryad = permanent(
        &mut state,
        BOB,
        CardDefinition {
            card_types: vec![CardType::Land, CardType::Creature],
            subtypes: vec!["Forest".into(), "Dryad".into()],
            power: Some(1),
            toughness: Some(1),
            ..Default::default()
        },
    );

    permanent(&mut state, ALICE, enchantment(vec![blood_moon()]));

    assert_eq!(
        state.effective_card(dryad).unwrap().subtypes,
        ["Dryad", MOUNTAIN]
    );
}

#[test]
fn an_ability_granted_in_layer_six_survives_the_type_change_of_layer_four() {
    let mut state = two_player_game();
    let dual = permanent(&mut state, BOB, dual_land());
    // The grant is older than the type change. Layer 4 applies first
    // whatever the timestamps are (CR 613.1).
    state.add_continuous_effect(ContinuousEffect::new(
        dual,
        Layer::Ability,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(dual),
        Modification::AddKeyword(Keyword::Hexproof),
    ));

    permanent(&mut state, ALICE, enchantment(vec![blood_moon()]));

    let land = state.effective_card(dual).unwrap();
    assert_eq!(land.subtypes, [MOUNTAIN]);
    assert!(land.has_keyword(&Keyword::Hexproof));
}

#[test]
fn a_source_that_lost_its_abilities_has_no_static_effect() {
    let mut state = two_player_game();
    let mine = add_creature(&mut state, ALICE, 2, 2);
    let source = permanent(&mut state, ALICE, enchantment(vec![anthem()]));

    state.add_continuous_effect(ContinuousEffect::new(
        source,
        Layer::Ability,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(source),
        Modification::RemoveAbilities,
    ));

    assert_eq!(power_toughness(&state, mine), (Some(2), Some(2)));
}

#[test]
fn a_card_that_would_enter_is_read_with_the_static_effects_that_would_apply() {
    let mut state = two_player_game();
    permanent(&mut state, ALICE, enchantment(vec![blood_moon()]));
    let in_hand = add_object(&mut state, BOB, dual_land());

    let printed = state.effective_card(in_hand).unwrap();
    let entering = state.effective_card_as_entering(in_hand).unwrap();

    assert_eq!(printed.subtypes, [PLAINS, "Gate"]);
    assert_eq!(entering.subtypes, [MOUNTAIN]);
}

#[test]
fn an_effect_on_one_permanent_does_not_follow_it_after_it_left_and_came_back() {
    let mut state = two_player_game();
    let creature = add_creature(&mut state, ALICE, 2, 2);
    state.add_continuous_effect(ContinuousEffect::new(
        creature,
        Layer::PowerToughnessC,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(creature),
        Modification::ModifyPT {
            power: 3,
            toughness: 3,
        },
    ));
    assert_eq!(power_toughness(&state, creature), (Some(5), Some(5)));

    // CR 400.7: it comes back as a new object.
    state.move_object(creature, ZoneType::Hand);
    state.move_object(creature, ZoneType::Battlefield);

    assert_eq!(power_toughness(&state, creature), (Some(2), Some(2)));
}

#[test]
fn an_effect_with_no_end_lasts_past_the_turn_and_ends_with_its_permanent() {
    let mut state = two_player_game();
    let creature = add_creature(&mut state, ALICE, 2, 2);
    state.add_continuous_effect(ContinuousEffect::new(
        creature,
        Layer::Type,
        Duration::Indefinite,
        AffectedSelector::Object(creature),
        Modification::AddTypes {
            card_types: vec![],
            subtypes: vec!["Angel".into()],
            supertypes: vec![],
        },
    ));

    let battlefield = state.battlefield.clone();
    state.continuous_effects.cleanup_end_of_turn(&battlefield);
    assert_eq!(state.effective_card(creature).unwrap().subtypes, ["Angel"]);

    state.move_object(creature, ZoneType::Graveyard);
    let battlefield = state.battlefield.clone();
    state.continuous_effects.cleanup_end_of_turn(&battlefield);
    assert_eq!(state.continuous_effects.len(), 0);
}
