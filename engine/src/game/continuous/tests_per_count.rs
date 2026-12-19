use std::collections::HashMap;

use super::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification, StaticContinuous};
use crate::game::ability::{ActivatedAbility, StaticAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::effect::extended::{ExtendedFilter, ObjectEpoch};
use crate::game::effect::{ControllerFilter, Filter, Selector};
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::state::tests_helper::{add_creature, add_object, two_player_game};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const BOB: &str = "bob";

fn artifacts_you_control() -> Selector {
    Selector::Permanents {
        controller: ControllerFilter::You,
        filters: vec![Filter::Extended(ExtendedFilter::CardType(
            CardType::Artifact,
        ))],
    }
}

/// A 0/0 artifact creature that gets +1/+1 for each artifact its
/// controller controls.
fn construct() -> CardDefinition {
    let grows = StaticContinuous {
        layer: Layer::PowerToughnessC,
        affected: AffectedSelector::Source,
        modification: Modification::ModifyPTPerCount {
            power: 1,
            toughness: 1,
            count: artifacts_you_control(),
        },
        condition: None,
    };
    let mut definition = CardDefinition {
        name: "Construct".into(),
        card_types: vec![CardType::Artifact, CardType::Creature],
        power: Some(0),
        toughness: Some(0),
        ..Default::default()
    };
    definition.abilities.static_abilities =
        HashMap::from([(ZoneType::Battlefield, vec![StaticAbility::from(grows)])]);
    definition
}

fn artifact() -> CardDefinition {
    CardDefinition {
        name: "Bauble".into(),
        card_types: vec![CardType::Artifact],
        ..Default::default()
    }
}

fn put(state: &mut GameState, owner: &str, definition: CardDefinition) -> ObjectId {
    let id = add_object(state, owner, definition);
    state.battlefield.insert(id);
    id
}

fn power_toughness(state: &GameState, id: ObjectId) -> (i32, i32) {
    let card = state.effective_card(id).unwrap();
    (card.power.unwrap(), card.toughness.unwrap())
}

// CR 613.4c: two Constructs count each other without waiting on each
// other's power and toughness.
#[test]
fn two_constructs_each_count_every_artifact_their_controller_controls() {
    let mut state = two_player_game();
    let first = put(&mut state, ALICE, construct());
    let second = put(&mut state, ALICE, construct());
    put(&mut state, ALICE, artifact());
    put(&mut state, BOB, artifact());

    assert_eq!(power_toughness(&state, first), (3, 3));
    assert_eq!(power_toughness(&state, second), (3, 3));
}

// CR 613.1d, 613.4c: a permanent that becomes an artifact in layer 4 is
// counted.
#[test]
fn a_permanent_made_an_artifact_by_an_effect_is_counted() {
    let mut state = two_player_game();
    let construct = put(&mut state, ALICE, construct());
    let bear = add_creature(&mut state, ALICE, 2, 2);
    assert_eq!(power_toughness(&state, construct), (1, 1));

    state.add_continuous_effect(ContinuousEffect::new(
        bear,
        Layer::Type,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(bear),
        Modification::AddTypes {
            card_types: vec![CardType::Artifact],
            subtypes: vec![],
            supertypes: vec![],
        },
    ));

    assert_eq!(power_toughness(&state, construct), (2, 2));
}

#[test]
fn remove_keyword_takes_a_keyword_away() {
    let mut state = two_player_game();
    let bear = add_creature(&mut state, ALICE, 2, 2);
    state.objects.get_mut(&bear).unwrap().keywords = [(Keyword::Hexproof, 1)].into();
    state.add_continuous_effect(ContinuousEffect::new(
        bear,
        Layer::Ability,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(bear),
        Modification::RemoveKeyword(Keyword::Hexproof),
    ));

    assert!(!state.has_effective_keyword(bear, &Keyword::Hexproof));
}

// CR 613.1f: a gained ability is an activated ability of the permanent.
#[test]
fn add_activated_ability_gives_the_permanent_a_mana_ability() {
    let mut state = two_player_game();
    let land = put(&mut state, ALICE, artifact());
    state.add_continuous_effect(ContinuousEffect::new(
        land,
        Layer::Ability,
        Duration::Indefinite,
        AffectedSelector::Object(land),
        Modification::AddActivatedAbility(Box::new(ActivatedAbility::tap_for(ManaType::Colorless))),
    ));

    let abilities = state
        .effective_card(land)
        .unwrap()
        .activated_abilities(ZoneType::Battlefield);
    assert_eq!(
        abilities,
        vec![ActivatedAbility::tap_for(ManaType::Colorless)]
    );
}

// CR 301.5a, 400.7: "equipped creature" is the creature at the stay the
// Equipment was attached to.
#[test]
fn attached_to_affects_the_equipped_creature_only_while_it_stays() {
    let mut state = two_player_game();
    let bear = add_creature(&mut state, ALICE, 2, 2);
    let boost = StaticContinuous {
        layer: Layer::PowerToughnessC,
        affected: AffectedSelector::AttachedTo,
        modification: Modification::ModifyPT {
            power: 1,
            toughness: 1,
        },
        condition: None,
    };
    let mut equipment = artifact();
    equipment.abilities.static_abilities =
        HashMap::from([(ZoneType::Battlefield, vec![StaticAbility::from(boost)])]);
    let equipment = put(&mut state, ALICE, equipment);
    let zone_timestamp = state.objects[&bear].zone_timestamp;
    state.objects.get_mut(&equipment).unwrap().attached_to = Some(ObjectEpoch {
        object_id: bear,
        zone_timestamp,
    });
    assert_eq!(power_toughness(&state, bear), (3, 3));

    state.objects.get_mut(&bear).unwrap().zone_timestamp = zone_timestamp + 1;

    assert_eq!(power_toughness(&state, bear), (2, 2));
}
