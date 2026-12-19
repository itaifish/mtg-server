use super::bot::{Bot, BotAction};
use super::storm::{splice_answer, splice_plan};
use super::style::Style;
use crate::cards::card_by_name;
use crate::engine::actions::cast::cost_to_cast;
use crate::engine::actions::cast_spell_with;
use crate::engine::actions::tests_support::{in_hand, main_phase_game, on_battlefield};
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, GameState};

const ALICE: &str = "alice";
const MOUNTAINS: usize = 4;
/// {1}{R} for Desperate Ritual and {1}{R} for its splice cost.
const RITUAL_WITH_SPLICE: u32 = 4;
const BOT_SEED: u64 = 0;

fn card_in_hand(state: &mut GameState, name: &str) -> ObjectId {
    in_hand(state, ALICE, card_by_name(name).unwrap().clone())
}

#[test]
fn the_splice_plan_adds_the_splice_cost_of_each_card_in_hand() {
    let mut state = main_phase_game();
    let cast = card_in_hand(&mut state, "Desperate Ritual");
    let spliced = card_in_hand(&mut state, "Desperate Ritual");
    let cost = cost_to_cast(&state, ALICE, cast, CastWay::Normal).unwrap();

    let (cards, total) = splice_plan(&state, ALICE, cast, &cost).unwrap();

    assert_eq!(cards, vec![spliced]);
    assert_eq!(total.mana_value(), RITUAL_WITH_SPLICE);
}

#[test]
fn no_splice_plan_for_a_spell_that_is_not_arcane() {
    let mut state = main_phase_game();
    let pyretic = card_in_hand(&mut state, "Pyretic Ritual");
    card_in_hand(&mut state, "Desperate Ritual");
    let cost = cost_to_cast(&state, ALICE, pyretic, CastWay::Normal).unwrap();

    assert!(splice_plan(&state, ALICE, pyretic, &cost).is_none());
}

#[test]
fn the_splice_answer_takes_as_many_cards_as_the_decision_allows() {
    let mut state = main_phase_game();
    let cast = card_in_hand(&mut state, "Desperate Ritual");
    let spliced = card_in_hand(&mut state, "Desperate Ritual");
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Red, RITUAL_WITH_SPLICE);
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: cast,
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();

    let decision = state.pending_decision.clone().unwrap();
    assert_eq!(
        splice_answer(&decision),
        Some(DecisionAnswer::Objects(vec![SpellTarget::Object(spliced)]))
    );
}

#[test]
fn the_purposeful_bot_splices_desperate_ritual_when_it_can_pay() {
    let mut state = main_phase_game();
    let mountain = card_by_name("Mountain").unwrap();
    for _ in 0..MOUNTAINS {
        on_battlefield(&mut state, ALICE, mountain.clone());
    }
    let first = card_in_hand(&mut state, "Desperate Ritual");
    let second = card_in_hand(&mut state, "Desperate Ritual");
    let mut bot = Bot::new(BOT_SEED, Style::Purposeful);

    let action = bot.step(&mut state).unwrap();

    assert!(matches!(action, Some(BotAction::Cast { .. })));
    let (cast, kept) = if state.stack.contains(&first) {
        (first, second)
    } else {
        (second, first)
    };
    assert_eq!(state.cast_record(cast).unwrap().spliced, vec![kept]);
}
