use super::decisions::creature_type_answer;
use super::mana::{mana_sources, mana_sources_for_spell, tapping_order};
use crate::engine::actions::tests_support::{
    in_hand, main_phase_game, on_battlefield, registered, ALICE,
};
use crate::engine::legal_actions::for_player;
use crate::game::ability::chosen_creature_type_counter;
use crate::game::card::ObjectId;
use crate::game::effect::extended::ExtendedAnswer;
use crate::game::mana::{Color, ManaCost, ManaSymbol};
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionAnswer, DecisionKind, GameState, PendingDecision,
};

const CAVERN: &str = "Cavern of Souls";
const ELDRAZI: &str = "Eldrazi";
const LINEBREAKER: &str = "Eldrazi Linebreaker";
const ELVES: &str = "Llanowar Elves";
const COLORLESS_ABILITY: usize = 0;
const RED_ABILITY: usize = 4;
const FIRST_TYPE: u32 = 0;

fn cavern_naming_eldrazi(state: &mut GameState) -> ObjectId {
    let cavern = on_battlefield(state, ALICE, registered(CAVERN));
    state
        .objects
        .get_mut(&cavern)
        .unwrap()
        .add_counters(chosen_creature_type_counter(ELDRAZI), 1);
    cavern
}

fn one_colored(color: Color) -> ManaCost {
    ManaCost {
        symbols: vec![ManaSymbol::Colored(color)],
    }
}

fn tapped_for(spell: &str, cost: &ManaCost) -> usize {
    let mut state = main_phase_game();
    let cavern = cavern_naming_eldrazi(&mut state);
    let spell = in_hand(&mut state, ALICE, registered(spell));
    let purpose = state.spell_purpose(spell);
    let sources = mana_sources_for_spell(&for_player(&state, ALICE), &purpose);
    tapping_order(&sources, cost)
        .into_iter()
        .find(|source| source.object_id == cavern)
        .expect("the cavern is a source")
        .ability_index
}

// CR 106.6
#[test]
fn the_bot_taps_cavern_of_souls_for_a_color_when_the_spell_is_of_the_chosen_type() {
    assert_eq!(
        tapped_for(LINEBREAKER, &one_colored(Color::Red)),
        RED_ABILITY
    );
}

#[test]
fn the_bot_taps_cavern_of_souls_only_for_colorless_for_a_spell_of_another_type() {
    assert_eq!(
        tapped_for(ELVES, &one_colored(Color::Green)),
        COLORLESS_ABILITY
    );
}

#[test]
fn the_sources_for_other_costs_leave_out_the_chosen_type_mana() {
    let mut state = main_phase_game();
    let cavern = cavern_naming_eldrazi(&mut state);
    let sources = mana_sources(&for_player(&state, ALICE));
    let order = tapping_order(&sources, &one_colored(Color::Red));
    let cavern_source = order
        .iter()
        .find(|source| source.object_id == cavern)
        .expect("the cavern is a source");

    assert_eq!(cavern_source.ability_index, COLORLESS_ABILITY);
}

fn decision(answer: AnswerContinuation) -> PendingDecision {
    PendingDecision {
        player_id: ALICE.into(),
        kind: DecisionKind::ChooseMode {
            min: 1,
            max: 1,
            options: vec![ELDRAZI.into()],
        },
        prompt: String::new(),
        continuation: Continuation::after(answer),
    }
}

// CR 205.3m
#[test]
fn the_bot_names_the_most_common_creature_type() {
    let names = decision(AnswerContinuation::Extended(
        ExtendedAnswer::CreatureTypeAsEnters {
            object_id: 0,
            options: vec![ELDRAZI.into()],
            tapped: false,
            then: None,
        },
    ));
    let wish = decision(AnswerContinuation::Extended(
        ExtendedAnswer::WishForArtifact,
    ));

    assert_eq!(
        creature_type_answer(&names),
        Some(DecisionAnswer::Modes(vec![FIRST_TYPE]))
    );
    assert_eq!(creature_type_answer(&wish), None);
}
