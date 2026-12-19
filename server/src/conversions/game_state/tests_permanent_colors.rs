use std::collections::BTreeMap;

use mtg_engine::game::ability::Abilities;
use mtg_engine::game::card::{CardDefinition, CardType, ObjectId};
use mtg_engine::game::effect::TokenDefinition;
use mtg_engine::game::mana::Color;
use mtg_engine::game::state::tests_helper::{add_object, two_player_game};
use mtg_engine::game::state::GameState;
use mtg_server_sdk::model as api;

use super::super::tests_support::{add_permanent, ALICE};
use super::game_state_output;

const BEARS: &str = "Grizzly Bears";
const INSECT: &str = "Insect";

fn permanent(state: &GameState, object_id: ObjectId) -> api::PermanentInfo {
    game_state_output(state, None)
        .battlefield
        .unwrap()
        .into_iter()
        .find(|permanent| permanent.object_id == object_id as i64)
        .unwrap()
}

#[test]
fn a_permanent_carries_its_colors() {
    let mut state = two_player_game();
    let bears = add_permanent(&mut state, ALICE, BEARS);

    let info = permanent(&state, bears);

    assert_eq!(info.colors, Some(vec![api::CardColor::Green]));
}

fn token(state: &mut GameState, colors: Vec<Color>) -> ObjectId {
    let definition = TokenDefinition {
        name: INSECT.into(),
        card_types: vec![CardType::Creature],
        subtypes: vec![INSECT.into()],
        colors,
        power: Some(1),
        toughness: Some(1),
        keywords: BTreeMap::new(),
        abilities: Abilities::default(),
    };
    let id = add_object(state, ALICE, CardDefinition::from(definition));
    state.battlefield.insert(id);
    id
}

// CR 105.1: the colors come in white, blue, black, red, green order.
#[test]
fn a_token_carries_its_colors_in_color_order() {
    let mut state = two_player_game();
    let insect = token(&mut state, vec![Color::Green, Color::Black]);

    let info = permanent(&state, insect);

    assert_eq!(
        info.colors,
        Some(vec![api::CardColor::Black, api::CardColor::Green])
    );
}

#[test]
fn a_colorless_permanent_carries_an_empty_list() {
    let mut state = two_player_game();
    let colorless = token(&mut state, vec![]);

    let info = permanent(&state, colorless);

    assert_eq!(info.colors, Some(vec![]));
}
