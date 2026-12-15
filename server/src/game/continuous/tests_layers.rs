use super::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::card::{CardDefinition, CardType};
use crate::game::state::tests_helper::{add_object, two_player_game};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

fn permanent(state: &mut GameState, owner: &str, definition: CardDefinition) -> u64 {
    let id = add_object(state, owner, definition);
    state.move_object(id, ZoneType::Battlefield);
    id
}

fn creature() -> CardDefinition {
    CardDefinition {
        name: "Test".into(),
        card_types: vec![CardType::Creature],
        power: Some(2),
        toughness: Some(2),
        ..Default::default()
    }
}

fn set_pt(id: u64, power: i32, toughness: i32) -> ContinuousEffect {
    ContinuousEffect::new(
        id,
        Layer::PowerToughnessB,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(id),
        Modification::SetPT { power, toughness },
    )
}

#[test]
fn later_timestamp_wins_within_a_layer() {
    let mut state = two_player_game();
    let id = permanent(&mut state, "alice", creature());
    state
        .continuous_effects
        .add_with_timestamp(set_pt(id, 1, 1), 1);
    state
        .continuous_effects
        .add_with_timestamp(set_pt(id, 4, 4), 2);

    let effective = state.effective_card(id).unwrap();

    assert_eq!(effective.power, Some(4));
    assert_eq!(effective.toughness, Some(4));
}

#[test]
fn earlier_timestamp_does_not_beat_a_later_add_order() {
    let mut state = two_player_game();
    let id = permanent(&mut state, "alice", creature());
    state
        .continuous_effects
        .add_with_timestamp(set_pt(id, 4, 4), 2);
    state
        .continuous_effects
        .add_with_timestamp(set_pt(id, 1, 1), 1);

    let effective = state.effective_card(id).unwrap();

    assert_eq!(effective.power, Some(4));
    assert_eq!(effective.toughness, Some(4));
}

#[test]
fn layer_7b_set_applies_before_layer_7c_modifier_regardless_of_timestamp() {
    let mut state = two_player_game();
    let id = permanent(&mut state, "alice", creature());
    state.continuous_effects.add_with_timestamp(
        ContinuousEffect::new(
            id,
            Layer::PowerToughnessC,
            Duration::UntilEndOfTurn,
            AffectedSelector::Object(id),
            Modification::ModifyPT {
                power: 2,
                toughness: 2,
            },
        ),
        1,
    );
    state
        .continuous_effects
        .add_with_timestamp(set_pt(id, 1, 1), 100);

    let effective = state.effective_card(id).unwrap();

    assert_eq!(effective.power, Some(3));
    assert_eq!(effective.toughness, Some(3));
}

#[test]
fn type_color_and_ability_layers_apply_before_power_and_toughness() {
    let mut state = two_player_game();
    let id = permanent(&mut state, "alice", creature());
    state.continuous_effects.add(ContinuousEffect::new(
        id,
        Layer::Color,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(id),
        Modification::SetColors(vec![crate::game::mana::Color::Red]),
    ));
    state.continuous_effects.add(ContinuousEffect::new(
        id,
        Layer::Ability,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(id),
        Modification::AddKeyword(crate::game::keyword::Keyword::Flying),
    ));
    state.continuous_effects.add(ContinuousEffect::new(
        id,
        Layer::Type,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(id),
        Modification::AddTypes {
            card_types: vec![],
            subtypes: vec!["Wizard".into()],
            supertypes: vec![],
        },
    ));

    let effective = state.effective_card(id).unwrap();

    assert_eq!(effective.colors, vec![crate::game::mana::Color::Red]);
    assert!(effective.has_keyword(&crate::game::keyword::Keyword::Flying));
    assert!(effective.subtypes.contains(&"Wizard".to_string()));
    assert!(effective.is_creature());
}
