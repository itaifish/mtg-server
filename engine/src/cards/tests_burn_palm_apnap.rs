use super::tests_burn_support::{palm_names, BEARS, STARTING_LIFE};
use super::tests_ponza_support::{alice_has_priority, bob_has_priority, bobs_turn};
use super::tests_support::{answer, game, life, permanent, resolve, ALICE, BOB};
use crate::engine::actions::check_state_and_triggers;
use crate::engine::actions::tests_support::push_ability;
use crate::game::card::ObjectId;
use crate::game::continuous::class_level_counter;
use crate::game::effect::extended::ExtendedEffect;
use crate::game::effect::{PlayerSpec, Value};
use crate::game::event::DamageTarget;
use crate::game::state::{DecisionAnswer, GameState, Player};

const CAROL: &str = "carol";
const CAROL_NAME: &str = "Carol";
const CAROL_INDEX: usize = 2;
const TALENT: &str = "Artist's Talent";
const LEVEL_COUNTERS: u32 = 2;
const TALENT_BONUS: u32 = 2;
const PING: u32 = 1;
const BONUS_FIRST: u32 = 0;
const SHIELD_FIRST: u32 = 1;

fn both_opponents_shielded_from_carols_bears() -> (GameState, ObjectId) {
    let mut state = game();
    state.add_player(Player::new(CAROL, CAROL_NAME));
    let talent = permanent(&mut state, CAROL, TALENT);
    state
        .objects
        .get_mut(&talent)
        .unwrap()
        .add_counters(class_level_counter(), LEVEL_COUNTERS);
    let bears = permanent(&mut state, CAROL, BEARS);
    alice_has_priority(&mut state);
    palm_names(&mut state, ALICE, bears);
    bob_has_priority(&mut state);
    palm_names(&mut state, BOB, bears);
    (state, bears)
}

fn chooser(state: &GameState) -> &str {
    &state
        .pending_decision
        .as_ref()
        .expect("an order choice")
        .player_id
}

fn ping_each_opponent() -> ExtendedEffect {
    ExtendedEffect::DamagePlayers {
        amount: Value::Constant(PING),
        player: PlayerSpec::Opponent,
    }
}

// CR 616.1, 101.4: the damage to Alice is dealt first, and Bob is the
// active player, so Bob chooses before Alice.
#[test]
fn the_active_player_chooses_the_order_of_the_damage_effects_first() {
    let (mut state, bears) = both_opponents_shielded_from_carols_bears();
    bobs_turn(&mut state);
    push_ability(
        &mut state,
        CAROL,
        bears,
        ping_each_opponent().into(),
        vec![],
    );

    resolve(&mut state);
    assert_eq!(chooser(&state), BOB);
    answer(&mut state, BOB, DecisionAnswer::Modes(vec![SHIELD_FIRST]));
    assert_eq!(chooser(&state), ALICE);
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![BONUS_FIRST]));

    assert!(state.pending_decision.is_none());
    assert!(state.pending_damage.is_empty());
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(life(&state, BOB), STARTING_LIFE);
    let reflected = PING + PING + TALENT_BONUS;
    assert_eq!(life(&state, CAROL), STARTING_LIFE - reflected as i32);
}

// CR 101.4: after the active player, the players choose in turn order.
// Carol is the active player and has no choice, and Alice follows her, so
// Alice chooses before Bob though the damage to Bob waited first.
#[test]
fn the_players_after_the_active_player_choose_in_turn_order() {
    let (mut state, bears) = both_opponents_shielded_from_carols_bears();
    state.active_player_index = CAROL_INDEX;
    state.deal_damage(bears, DamageTarget::Player(BOB.into()), PING, false);
    state.deal_damage(bears, DamageTarget::Player(ALICE.into()), PING, false);

    check_state_and_triggers(&mut state);
    assert_eq!(chooser(&state), ALICE);
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![SHIELD_FIRST]));
    assert_eq!(chooser(&state), BOB);
    answer(&mut state, BOB, DecisionAnswer::Modes(vec![SHIELD_FIRST]));

    assert!(state.pending_damage.is_empty());
    assert_eq!(life(&state, CAROL), STARTING_LIFE - (PING + PING) as i32);
}
