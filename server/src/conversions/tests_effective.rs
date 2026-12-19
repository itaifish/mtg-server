use mtg_engine::game::card::ObjectId;
use mtg_engine::game::continuous::{
    AffectedSelector, ContinuousEffect, Duration, Layer, Modification,
};
use mtg_engine::game::keyword::Keyword;
use mtg_engine::game::state::tests_helper::two_player_game;
use mtg_engine::game::state::GameState;
use mtg_server_sdk::model as api;

use super::game_state_output;
use super::tests_support::{add_permanent, ALICE, BOB};

fn permanent(state: &GameState, object_id: ObjectId) -> api::PermanentInfo {
    game_state_output(state, None)
        .battlefield
        .unwrap()
        .into_iter()
        .find(|permanent| permanent.object_id == object_id as i64)
        .unwrap()
}

#[test]
fn a_permanent_is_shown_with_its_power_and_toughness_after_static_effects() {
    let mut state = two_player_game();
    let bears = add_permanent(&mut state, ALICE, "Grizzly Bears");
    state.add_continuous_effect(ContinuousEffect::new(
        bears,
        Layer::PowerToughnessC,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(bears),
        Modification::ModifyPT {
            power: 3,
            toughness: 1,
        },
    ));

    let shown = permanent(&state, bears);

    assert_eq!((shown.power, shown.toughness), (Some(2), Some(2)));
    assert_eq!(
        (shown.effective_power, shown.effective_toughness),
        (Some(5), Some(3))
    );
}

#[test]
fn a_nonbasic_land_under_blood_moon_is_shown_as_a_mountain() {
    let mut state = two_player_game();
    let foundry = add_permanent(&mut state, BOB, "Sacred Foundry");
    add_permanent(&mut state, ALICE, "Blood Moon");

    let shown = permanent(&state, foundry);

    assert_eq!(shown.subtypes, ["Mountain"]);
    assert_eq!(shown.card_types, ["Land"]);
}

#[test]
fn a_keyword_from_an_effect_is_shown_and_haste_ends_summoning_sickness() {
    let mut state = two_player_game();
    let bears = add_permanent(&mut state, ALICE, "Grizzly Bears");
    state.objects.get_mut(&bears).unwrap().summoning_sick = true;
    assert!(permanent(&state, bears).summoning_sick);

    state.add_continuous_effect(ContinuousEffect::new(
        bears,
        Layer::Ability,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(bears),
        Modification::AddKeyword(Keyword::Haste),
    ));

    let shown = permanent(&state, bears);
    assert_eq!(shown.keywords, ["Haste"]);
    assert!(!shown.summoning_sick);
}
