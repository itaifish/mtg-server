//! The opponent's face-down cards, put into a real game: rewriting the card
//! under each one leaves the agent's view and encoded row unchanged.

use mtg_bots_contract::encode::encode;
use mtg_bots_contract::view::{Candidate, CandidateValues, DecisionPoint};
use mtg_bots_contract::vocab::{CandKind, DecisionKind, Seat};
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::effect::allosaurus::face_down_definition;
use mtg_engine::game::zone::ZoneType;
use mtg_engine::soak::{Deck, Matchup};

use crate::config::EnvConfig;
use crate::env::Env;
use crate::presets::preset_lists;

const SEED: u64 = 5;
const REWRITE_SEED: u64 = 17;

fn yes_no() -> DecisionPoint {
    let candidate = |kind| Candidate {
        kind,
        card: None,
        refs: [None, None],
        values: CandidateValues::default(),
    };
    DecisionPoint {
        kind: DecisionKind::YesNo,
        candidates: vec![candidate(CandKind::Yes), candidate(CandKind::No)],
    }
}

fn observation(env: &Env) -> String {
    let view = env.observe(Seat::Play);
    let row = encode(&view, &yes_no()).expect("the view encodes");
    format!("{view:?}{row:?}")
}

/// Turns the opponent's top library card face down in `zone`.
fn face_down(env: &mut Env, zone: ZoneType) -> ObjectId {
    let opponent = env.seats.id(Seat::Draw).to_owned();
    let object = env.state.player_zones[&opponent].library[0];
    env.state.move_object(object, zone);
    let card = env.state.objects.get_mut(&object).expect("the card");
    let hidden = face_down_definition(&card.definition);
    card.become_copy(hidden);
    object
}

#[test]
fn the_card_under_a_face_down_permanent_never_reaches_the_agent() {
    let mut env = Env::new(
        &preset_lists(Matchup {
            first: Deck::EsperGoryos,
            second: Deck::AllosaurusCombo,
        }),
        SEED,
        &EnvConfig::default(),
    )
    .expect("the game starts");
    face_down(&mut env, ZoneType::Battlefield);
    face_down(&mut env, ZoneType::Exile);
    env.sync();
    let before = observation(&env);
    let mut changed = env.clone();
    let rewritten = changed
        .rewrite_hidden(Seat::Play, REWRITE_SEED)
        .expect("the rewritten game lists its decision");
    assert_eq!(rewritten.face_down, 2);
    assert!(rewritten.hand > 0 && rewritten.library > 0 && rewritten.sideboard > 0);
    assert_eq!(before, observation(&changed));
}
