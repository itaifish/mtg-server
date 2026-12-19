use mtg_engine::game::stack::StackEntry;
use mtg_engine::game::state::tests_helper::{add_to_hand, two_player_game};
use mtg_engine::game::state::{AutoPassMode, PassStop, PassUntil};
use mtg_server_sdk::model as api;

use super::tests_support::{ALICE, BOB};
use super::{auto_pass_mode, game_state_output, ConvertInto};

const SPELL: &str = "Grapeshot";
const STOPS: [(api::AutoPassModeEnum, PassStop); 3] = [
    (api::AutoPassModeEnum::UntilStackEmpty, PassStop::StackEmpty),
    (api::AutoPassModeEnum::UntilEndOfTurn, PassStop::EndOfTurn),
    (api::AutoPassModeEnum::UntilMyNextTurn, PassStop::NextTurn),
];

fn set_auto_pass(mode: api::AutoPassModeEnum) -> api::SetAutoPassAction {
    api::SetAutoPassAction {
        mode,
        stop_at_phase: None,
    }
}

#[test]
fn each_pass_until_mode_carries_the_stack_the_player_saw() {
    let mut state = two_player_game();
    let spell = add_to_hand(&mut state, SPELL, BOB);
    state.stack.push(StackEntry::spell(spell, BOB, vec![], 0));

    for (mode, stop) in STOPS {
        assert_eq!(
            auto_pass_mode(&set_auto_pass(mode), &state),
            AutoPassMode::Until(PassUntil::new(stop, &state))
        );
    }
    let AutoPassMode::Until(pass) = auto_pass_mode(
        &set_auto_pass(api::AutoPassModeEnum::UntilStackEmpty),
        &state,
    ) else {
        panic!("expected a pass until mode");
    };
    assert!(pass.known_stack.contains(&spell));
}

#[test]
fn each_pass_until_mode_is_shown_as_the_mode_the_player_chose() {
    let state = two_player_game();

    for (mode, stop) in STOPS {
        let shown: api::AutoPassModeEnum =
            (&AutoPassMode::Until(PassUntil::new(stop, &state))).convert_into();
        assert_eq!(shown, mode);
    }
}

#[test]
fn the_state_shows_the_auto_pass_mode_of_the_viewer_only() {
    let mut state = two_player_game();
    let mode = auto_pass_mode(
        &set_auto_pass(api::AutoPassModeEnum::UntilMyNextTurn),
        &state,
    );
    state.set_auto_pass(ALICE, mode);

    assert_eq!(
        game_state_output(&state, Some(ALICE)).auto_pass,
        Some(api::AutoPassModeEnum::UntilMyNextTurn)
    );
    assert_eq!(
        game_state_output(&state, Some(BOB)).auto_pass,
        Some(api::AutoPassModeEnum::None)
    );
    assert_eq!(game_state_output(&state, None).auto_pass, None);
}
