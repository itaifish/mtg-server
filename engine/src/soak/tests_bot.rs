use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::bot::Bot;
use super::decisions::{minimal_answer, random_answer};
use super::mana::{is_payment_refusal, payment_from_pool};
use super::matchup::{new_lobby, MATCHUPS, SEATS};
use super::runner::{play, Outcome};
use super::style::Style;
use crate::engine::actions::ActionError;
use crate::game::mana::{Color, ManaCost, ManaPool, ManaSymbol, ManaType};
use crate::game::stack::SpellTarget;
use crate::game::state::{Continuation, DecisionAnswer, DecisionKind, GameStatus, PendingDecision};

const SEED: u64 = 11;
const ANSWER_SAMPLES: u64 = 200;
/// Readying both seats, choosing who goes first and two mulligans each
/// take fewer steps than this.
const MAX_PREGAME_STEPS: usize = 12;
const DECK_SIZE: usize = 60;

fn decision(kind: DecisionKind) -> PendingDecision {
    PendingDecision {
        player_id: SEATS[0].to_string(),
        kind,
        prompt: String::new(),
        continuation: Continuation::default(),
    }
}

#[test]
fn the_same_seed_plays_the_same_game() {
    let first = play(MATCHUPS[0], SEED, Style::Classic, None);
    let second = play(MATCHUPS[0], SEED, Style::Classic, None);

    assert_eq!(first.outcome, second.outcome);
    assert_eq!(first.steps, second.steps);
    assert_eq!(first.turns, second.turns);
    assert_eq!(first.trail, second.trail);
}

#[test]
fn a_step_limit_stops_the_replay() {
    let report = play(
        MATCHUPS[0],
        SEED,
        Style::Classic,
        Some(MAX_PREGAME_STEPS as u32),
    );

    assert_eq!(report.outcome, Outcome::Stopped);
    assert_eq!(report.steps, MAX_PREGAME_STEPS as u32);
}

#[test]
fn the_bot_starts_the_game_through_the_pregame_actions() {
    let mut state = new_lobby(MATCHUPS[1], SEED, Style::Classic).state;
    let mut bot = Bot::new(SEED, Style::Classic);
    for _ in 0..MAX_PREGAME_STEPS {
        if state.status == GameStatus::InProgress {
            break;
        }
        bot.step(&mut state).unwrap();
    }

    assert_eq!(state.status, GameStatus::InProgress);
    for seat in SEATS {
        let zones = &state.player_zones[seat];
        assert_eq!(zones.library.len() + zones.hand.len(), DECK_SIZE);
    }
}

#[test]
fn colored_symbols_are_paid_before_generic_mana() {
    let mut pool = ManaPool::default();
    pool.add(ManaType::Red, 1);
    pool.add(ManaType::White, 2);
    let cost = ManaCost {
        symbols: vec![ManaSymbol::Generic(2), ManaSymbol::Colored(Color::Red)],
    };

    let payment = payment_from_pool(&pool, &cost);

    assert_eq!(
        payment,
        vec![vec![ManaType::White, ManaType::White], vec![ManaType::Red]]
    );
}

#[test]
fn a_symbol_the_pool_cannot_pay_gets_no_mana() {
    let mut pool = ManaPool::default();
    pool.add(ManaType::Colorless, 1);
    let cost = ManaCost {
        symbols: vec![ManaSymbol::Colored(Color::White), ManaSymbol::Generic(2)],
    };

    let payment = payment_from_pool(&pool, &cost);

    assert_eq!(payment, vec![vec![], vec![ManaType::Colorless]]);
}

#[test]
fn only_mana_refusals_count_as_payment_refusals() {
    assert!(is_payment_refusal(&ActionError::Illegal(
        "not enough mana in the pool to pay the cost".into()
    )));
    assert!(is_payment_refusal(&ActionError::Illegal(
        "invalid payment for symbol: {R}".into()
    )));
    assert!(!is_payment_refusal(&ActionError::Illegal(
        "card is not in your hand".into()
    )));
    assert!(!is_payment_refusal(&ActionError::Unimplemented(
        "not enough mana".into()
    )));
}

#[test]
fn random_object_answers_stay_within_the_bounds() {
    let legal: Vec<SpellTarget> = (1..=4).map(SpellTarget::Object).collect();
    let choice = decision(DecisionKind::ChooseObjects {
        min: 1,
        max: 2,
        legal: legal.clone(),
        reveal_hidden: false,
        allow_repeats: false,
    });
    let mut rng = ChaCha8Rng::seed_from_u64(SEED);
    for _ in 0..ANSWER_SAMPLES {
        let DecisionAnswer::Objects(picks) = random_answer(&mut rng, &choice) else {
            panic!("an object choice gets objects");
        };
        assert!((1..=2).contains(&picks.len()), "{picks:?}");
        assert!(picks.iter().all(|pick| legal.contains(pick)));
        assert_ne!(picks.first(), picks.get(1), "{picks:?}");
    }
}

#[test]
fn random_mode_and_number_answers_stay_within_the_bounds() {
    let modes = decision(DecisionKind::ChooseMode {
        min: 2,
        max: 2,
        options: vec![String::new(); 4],
    });
    let number = decision(DecisionKind::ChooseNumber { min: 1, max: 3 });
    let mut rng = ChaCha8Rng::seed_from_u64(SEED);
    for _ in 0..ANSWER_SAMPLES {
        let DecisionAnswer::Modes(chosen) = random_answer(&mut rng, &modes) else {
            panic!("a mode choice gets modes");
        };
        assert_eq!(chosen.len(), 2);
        assert!(chosen[0] < chosen[1] && chosen[1] < 4, "{chosen:?}");
        let DecisionAnswer::Number(value) = random_answer(&mut rng, &number) else {
            panic!("a number choice gets a number");
        };
        assert!((1..=3).contains(&value));
    }
}

#[test]
fn the_minimal_answer_takes_the_first_choices() {
    let choice = decision(DecisionKind::ChooseObjects {
        min: 2,
        max: 3,
        legal: (1..=4).map(SpellTarget::Object).collect(),
        reveal_hidden: false,
        allow_repeats: false,
    });

    assert_eq!(
        minimal_answer(&choice),
        Some(DecisionAnswer::Objects(vec![
            SpellTarget::Object(1),
            SpellTarget::Object(2)
        ]))
    );
}
