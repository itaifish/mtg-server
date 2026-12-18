use mtg_bots_contract::constants::{cat_slot, CAND_NUM, F_CAT, F_NUM};
use mtg_bots_contract::episode::{
    CheckpointId, Decision, Episode, EpisodeEnd, EpisodeGame, EpisodeId, Outcome, Steps,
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
    let candidate = EncodedCandidate {
        kind: CandKind::Yes,
        refs: [None, None],
        num: [0.0; CAND_NUM],
    };
    ObsRow::new(
        deck,
        vec![Token {
            cat,
            num: [0.0; F_NUM],
        }],
        vec![candidate; candidates],
    )
    .expect("valid")
}

fn decision(deck: DeckId) -> Decision {
    Decision::new(1, DecisionKind::YesNo, obs(deck, 2), CandidateIndex(1)).expect("valid")
}

fn game() -> EpisodeGame {
    EpisodeGame {
        id: EpisodeId([7; 16]),
        seed: 1,
        seat: Seat::Play,
        deck: DECK,
        opponent_deck: DeckId(22),
        opponent_checkpoint: None,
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
fn episode_ends_map_to_rewards_and_flags() {
    let table = [
        (EpisodeEnd::Terminal(Outcome::Win), 1.0, true, false),
        (EpisodeEnd::Terminal(Outcome::Loss), -1.0, true, false),
        (EpisodeEnd::Terminal(Outcome::Draw), 0.0, true, false),
        (EpisodeEnd::Truncated, 0.0, false, true),
    ];
    for (end, reward, terminal, truncated) in table {
        assert_eq!(end.reward(), reward);
        assert_eq!(
            EpisodeEnd::from_flags(reward, terminal, truncated).expect("valid"),
            end
        );
    }
    for (reward, terminal, truncated) in [
        (0.0, true, true),
        (0.0, false, false),
        (1.0, false, true),
        (0.5, true, false),
    ] {
        assert!(EpisodeEnd::from_flags(reward, terminal, truncated).is_err());
    }
}

#[test]
fn forced_and_out_of_range_decisions_fail() {
    let forced = Decision::new(1, DecisionKind::YesNo, obs(DECK, 1), CandidateIndex(0))
        .expect_err("invalid");
    assert!(matches!(forced, ContractError::ForcedDecision));
    let out_of_range = Decision::new(1, DecisionKind::YesNo, obs(DECK, 2), CandidateIndex(2))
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
fn episodes_need_decisions_of_their_deck() {
    let empty =
        Episode::new(game(), Steps::Cloned(vec![]), EpisodeEnd::Truncated).expect_err("invalid");
    assert!(matches!(empty, ContractError::EmptyEpisode));
    let mismatch = Episode::new(
        game(),
        Steps::Cloned(vec![decision(DeckId(9))]),
        EpisodeEnd::Truncated,
    )
    .expect_err("invalid");
    assert!(matches!(
        mismatch,
        ContractError::DeckMismatch { episode: 8, row: 9 }
    ));
    let cloned = Episode::new(
        game(),
        Steps::Cloned(vec![decision(DECK)]),
        EpisodeEnd::Truncated,
    )
    .expect("valid");
    assert_eq!(cloned.policy_version(), 0);
}
