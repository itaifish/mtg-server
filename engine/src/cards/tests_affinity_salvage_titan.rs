use super::tests_affinity_support::choose;
use super::tests_support::{
    answer, game, graveyard, hand, in_graveyard, in_hand, object, permanent, resolve, ALICE,
};
use crate::engine::actions::ability_cost::NOT_ENOUGH_OBJECTS;
use crate::engine::actions::activate_ability;
use crate::engine::actions::cast::{INVALID_SACRIFICE, WAY_NOT_AVAILABLE};
use crate::engine::actions::cast_spell_with;
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const TITAN: &str = "Salvage Titan";
const SACRIFICE_WAY: CastWay = CastWay::Alternative(0);
const RETURN_ABILITY: usize = 0;
const ARTIFACTS: [&str; 3] = ["Claws of Gix", "Welding Jar", "Mishra's Bauble"];

fn artifacts_on_battlefield(state: &mut GameState) -> Vec<ObjectId> {
    ARTIFACTS
        .iter()
        .map(|name| permanent(state, ALICE, name))
        .collect()
}

fn artifacts_in_graveyard(state: &mut GameState, names: &[&str]) -> Vec<ObjectId> {
    names
        .iter()
        .map(|name| in_graveyard(state, ALICE, name))
        .collect()
}

fn sacrifice_cast(object_id: ObjectId, sacrificed: Option<Vec<ObjectId>>) -> CastRequest {
    CastRequest {
        object_id,
        targets: Some(vec![]),
        way: Some(SACRIFICE_WAY),
        sacrificed,
        ..Default::default()
    }
}

fn zone(state: &GameState, object_id: ObjectId) -> Option<ZoneType> {
    state.find_zone(object_id).map(|(zone, _)| zone)
}

// CR 118.9: three artifacts are sacrificed in place of the mana cost, so the
// Titan is cast with no mana.
#[test]
fn salvage_titan_is_cast_by_sacrificing_three_artifacts() {
    let mut state = game();
    let titan = in_hand(&mut state, ALICE, TITAN);
    let artifacts = artifacts_on_battlefield(&mut state);

    cast_spell_with(
        &mut state,
        ALICE,
        sacrifice_cast(titan, Some(artifacts.clone())),
    )
    .unwrap();
    resolve(&mut state);

    assert!(state.battlefield.contains(&titan));
    for artifact in artifacts {
        assert!(graveyard(&state, ALICE).contains(&artifact));
    }
}

#[test]
fn salvage_titan_asks_which_artifacts_to_sacrifice_and_offers_only_artifacts() {
    let mut state = game();
    let titan = in_hand(&mut state, ALICE, TITAN);
    let artifacts = artifacts_on_battlefield(&mut state);
    let land = permanent(&mut state, ALICE, "Island");

    cast_spell_with(&mut state, ALICE, sacrifice_cast(titan, None)).unwrap();
    let decision = state.pending_decision.clone().expect("a sacrifice choice");
    let DecisionKind::ChooseObjects {
        min, max, legal, ..
    } = decision.kind
    else {
        panic!("expected an object choice, got {:?}", decision.kind);
    };
    assert_eq!((min, max), (3, 3));
    assert!(!legal.contains(&object(land)));
    assert!(artifacts.iter().all(|id| legal.contains(&object(*id))));

    let chosen = artifacts.iter().copied().map(object).collect();
    answer(&mut state, ALICE, DecisionAnswer::Objects(chosen));
    assert_eq!(zone(&state, titan), Some(ZoneType::Stack));
    assert!(state.battlefield.contains(&land));
}

#[test]
fn salvage_titan_cannot_be_cast_by_sacrifice_with_two_artifacts() {
    let mut state = game();
    let titan = in_hand(&mut state, ALICE, TITAN);
    permanent(&mut state, ALICE, "Claws of Gix");
    permanent(&mut state, ALICE, "Welding Jar");

    let result = cast_spell_with(&mut state, ALICE, sacrifice_cast(titan, None));

    assert_illegal(result, WAY_NOT_AVAILABLE);
    assert!(hand(&state, ALICE).contains(&titan));
}

#[test]
fn salvage_titan_refuses_a_land_chosen_for_the_sacrifice() {
    let mut state = game();
    let titan = in_hand(&mut state, ALICE, TITAN);
    let mut chosen = artifacts_on_battlefield(&mut state);
    chosen[0] = permanent(&mut state, ALICE, "Island");

    let result = cast_spell_with(&mut state, ALICE, sacrifice_cast(titan, Some(chosen)));

    assert_illegal(result, INVALID_SACRIFICE);
    assert!(hand(&state, ALICE).contains(&titan));
}

// The return ability works from the graveyard and exiles three artifact
// cards as its cost.
#[test]
fn salvage_titan_returns_to_hand_by_exiling_three_artifact_cards() {
    let mut state = game();
    let titan = in_graveyard(&mut state, ALICE, TITAN);
    let exiled = artifacts_in_graveyard(&mut state, &ARTIFACTS);
    in_graveyard(&mut state, ALICE, "Island");

    let listed = for_player(&state, ALICE).into_iter().any(|action| {
        matches!(action, LegalAction::ActivateAbility { object_id, .. } if object_id == titan)
    });
    assert!(listed, "the graveyard ability is a legal action");

    activate_ability(&mut state, ALICE, titan, RETURN_ABILITY, vec![], &[]).unwrap();
    for name in ARTIFACTS {
        choose(&mut state, ALICE, name);
    }
    resolve(&mut state);

    assert!(hand(&state, ALICE).contains(&titan));
    for card in exiled {
        assert_eq!(zone(&state, card), Some(ZoneType::Exile));
    }
}

#[test]
fn salvage_titan_needs_three_artifact_cards_in_the_graveyard() {
    let mut state = game();
    let titan = in_graveyard(&mut state, ALICE, TITAN);
    artifacts_in_graveyard(&mut state, &ARTIFACTS[..1]);
    in_graveyard(&mut state, ALICE, "Island");

    let result = activate_ability(&mut state, ALICE, titan, RETURN_ABILITY, vec![], &[]);

    assert_illegal(result, NOT_ENOUGH_OBJECTS);
}

// CR 400.7: a Titan that leaves the graveyard before the ability resolves
// is a new object, and the ability does not return it.
#[test]
fn salvage_titan_stays_in_exile_when_it_leaves_the_graveyard_first() {
    let mut state = game();
    let titan = in_graveyard(&mut state, ALICE, TITAN);
    artifacts_in_graveyard(&mut state, &ARTIFACTS);

    activate_ability(&mut state, ALICE, titan, RETURN_ABILITY, vec![], &[]).unwrap();
    for name in ARTIFACTS {
        choose(&mut state, ALICE, name);
    }
    state.move_object(titan, ZoneType::Exile);
    resolve(&mut state);

    assert_eq!(zone(&state, titan), Some(ZoneType::Exile));
}
