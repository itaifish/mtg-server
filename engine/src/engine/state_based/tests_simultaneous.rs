use super::check;
use crate::engine::actions::tests_support::{creature, on_battlefield, ALICE};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::state::tests_helper::two_player_game;
use crate::game::state::Player;

const LEGEND_NAME: &str = "Ragavan, Nimble Pilferer";
const LEGEND_TOUGHNESS: i32 = 1;
const LETHAL_DAMAGE: u32 = 1;
const ZERO_TOUGHNESS: i32 = 0;
const CAROL: &str = "carol";

fn legend() -> CardDefinition {
    CardDefinition {
        name: LEGEND_NAME.into(),
        card_types: vec![CardType::Creature],
        supertypes: vec![Supertype::Legendary],
        power: Some(2),
        toughness: Some(LEGEND_TOUGHNESS),
        ..Default::default()
    }
}

// CR 704.3: the damaged copy dies in the same check, so the legend rule has
// one copy left and asks nothing.
#[test]
fn a_legend_with_lethal_damage_dies_before_the_legend_rule_asks() {
    let mut state = two_player_game();
    let damaged = on_battlefield(&mut state, ALICE, legend());
    let healthy = on_battlefield(&mut state, ALICE, legend());
    state.objects.get_mut(&damaged).unwrap().damage_marked = LETHAL_DAMAGE;

    check(&mut state);

    assert!(state.pending_decision.is_none());
    assert!(!state.battlefield.contains(&damaged));
    assert!(state.battlefield.contains(&healthy));
}

#[test]
fn the_legend_rule_still_asks_when_no_copy_dies() {
    let mut state = two_player_game();
    on_battlefield(&mut state, ALICE, legend());
    on_battlefield(&mut state, ALICE, legend());

    check(&mut state);

    assert!(state.pending_decision.is_some());
}

// CR 704.3, 800.4a: in a game that goes on, the player who loses takes
// their objects with them, so the creature that would die in the same check
// is not moved.
#[test]
fn a_losing_players_dying_creature_leaves_with_them() {
    let mut state = two_player_game();
    state.add_player(Player::new(CAROL, "Carol"));
    let creature = on_battlefield(&mut state, ALICE, creature(1, ZERO_TOUGHNESS));
    state.get_player_mut(ALICE).unwrap().life_total = 0;

    check(&mut state);

    assert!(state.get_player(ALICE).unwrap().has_lost);
    assert!(!state.objects.contains_key(&creature));
}
