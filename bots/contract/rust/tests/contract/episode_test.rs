use mtg_bots_contract::constants::{cat_slot, CAND_NUM, F_CAT, F_NUM, NO_REF};
use mtg_bots_contract::episode::{
    CheckpointId, Decision, Episode, EpisodeEnd, EpisodeGame, EpisodeId, Opponent, Outcome, Steps,
};
use mtg_bots_contract::error::ContractError;
use mtg_bots_contract::ids::DeckId;
use mtg_bots_contract::tensors::{EncodedCandidate, ObsRow, Token};
use mtg_bots_contract::view::CandidateIndex;
use mtg_bots_contract::vocab::{CandKind, DecisionKind, Seat, TokenType, Vocabulary};

const DECK: DeckId = DeckId(8);

fn obs(deck: DeckId, candidates: usize) -> ObsRow {
    let mut cat = [0; F_CAT];
    cat[cat_slot::TOKEN_TYPE] = i32::from(TokenType::Global.code());
    cat[cat_slot::LINK] = NO_REF;
    cat[cat_slot::LINK_SECOND] = NO_REF;
    let kinds = [CandKind::Yes, CandKind::No];
    let candidates = kinds
        .iter()
        .take(candidates)
        .map(|kind| EncodedCandidate {
            kind: *kind,
            card: None,
            refs: [None, None],
            num: [0.0; CAND_NUM],
        })
        .collect();
    ObsRow::new(
        deck,
        vec![Token {
            cat,
            num: [0.0; F_NUM],
        }],
        candidates,
    )
    .expect("valid")
}

fn decision(game_step: u32, deck: DeckId) -> Decision {
    Decision::new(
        game_step,
        1,
        DecisionKind::YesNo,
        obs(deck, 2),
        CandidateIndex(1),
    )
    .expect("valid")
}

fn game() -> EpisodeGame {
    EpisodeGame {
        id: EpisodeId([7; 16]),
        game_seed: 1,
        policy_seed: 2,
        seat: Seat::Play,
        deck: DECK,
        opponent_deck: DeckId(22),
        opponent: Opponent::bot("purposeful", "48a5f52").expect("valid"),
    }
}

#[test]
fn checkpoint_ids_carry_the_policy_version() {
    let id: CheckpointId = "run-7-u00000042".parse().expect("valid");
    assert_eq!(id.run_id(), "run-7");
    assert_eq!(id.policy_version(), 42);
    assert_eq!(id.to_string(), "run-7-u00000042");
    assert_eq!(
        CheckpointId::new("run", 123_456_789)
            .expect("valid")
            .to_string(),
        "run-u123456789"
    );
}

#[test]
fn malformed_checkpoint_ids_fail() {
    for id in [
        "run-u42",
        "run-u0000004x",
        "-u00000001",
        "run00000001",
        "run-u000000001",
    ] {
        assert!(id.parse::<CheckpointId>().is_err(), "{id}");
    }
}

#[test]
fn opponents_round_trip_through_their_text() {
    for text in [
        "checkpoint:run-7-u00000042",
        "bot:purposeful@48a5f52",
        "bot:random@v1",
    ] {
        assert_eq!(text.parse::<Opponent>().expect("valid").to_string(), text);
    }
    for text in [
        "",
        "bot:purposeful",
        "bot:@v1",
        "human:alice",
        "checkpoint:run-u1",
        "bot:a b@v1",
    ] {
        assert!(text.parse::<Opponent>().is_err(), "{text}");
    }
}

#[test]
fn episode_ends_map_to_rewards_and_flags() {
    let table = [
        (EpisodeEnd::Terminal(Outcome::Win), 1.0, true, false),
        (EpisodeEnd::Terminal(Outcome::Loss), -1.0, true, false),
        (EpisodeEnd::Terminal(Outcome::Draw), 0.0, true, false),
        (EpisodeEnd::TurnCap, 0.0, false, true),
    ];
    for (end, reward, terminal, turn_cap) in table {
        assert_eq!(end.reward(), reward);
        assert_eq!(
            EpisodeEnd::from_flags(reward, terminal, turn_cap).expect("valid"),
            end
        );
    }
    for (reward, terminal, turn_cap) in [
        (0.0, true, true),
        (0.0, false, false),
        (1.0, false, true),
        (0.5, true, false),
    ] {
        assert!(EpisodeEnd::from_flags(reward, terminal, turn_cap).is_err());
    }
}

#[test]
fn forced_and_out_of_range_decisions_fail() {
    let forced = Decision::new(0, 1, DecisionKind::YesNo, obs(DECK, 1), CandidateIndex(0))
        .expect_err("invalid");
    assert!(matches!(forced, ContractError::ForcedDecision));
    let out_of_range = Decision::new(0, 1, DecisionKind::YesNo, obs(DECK, 2), CandidateIndex(2))
        .expect_err("invalid");
    assert!(matches!(
        out_of_range,
        ContractError::ActionOutOfRange {
            action: 2,
            candidates: 2
        }
    ));
}

#[test]
fn episodes_need_decisions_of_their_deck_in_game_order() {
    let empty =
        Episode::new(game(), Steps::Cloned(vec![]), EpisodeEnd::TurnCap).expect_err("invalid");
    assert!(matches!(empty, ContractError::EmptyEpisode));
    let mismatch = Episode::new(
        game(),
        Steps::Cloned(vec![decision(0, DeckId(9))]),
        EpisodeEnd::TurnCap,
    )
    .expect_err("invalid");
    assert!(matches!(
        mismatch,
        ContractError::DeckMismatch { episode: 8, row: 9 }
    ));
    let backwards = Episode::new(
        game(),
        Steps::Cloned(vec![decision(5, DECK), decision(5, DECK)]),
        EpisodeEnd::TurnCap,
    );
    assert!(matches!(
        backwards,
        Err(ContractError::GameStepOrder { row: 1 })
    ));
    let cloned = Episode::new(
        game(),
        Steps::Cloned(vec![decision(0, DECK), decision(3, DECK)]),
        EpisodeEnd::TurnCap,
    )
    .expect("valid");
    assert_eq!(cloned.policy_version(), None);
}
