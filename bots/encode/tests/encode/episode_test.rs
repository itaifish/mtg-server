use mtg_bots_contract::constants::stamp_key;
use mtg_bots_contract::episode::{
    CheckpointId, EpisodeEnd, EpisodeGame, EpisodeId, Opponent, Outcome, Steps,
};
use mtg_bots_contract::ids::DeckId;
use mtg_bots_contract::metadata::ShardMetadata;
use mtg_bots_contract::shard::{ShardReader, ShardWriter};
use mtg_bots_contract::view::CandidateIndex;
use mtg_bots_contract::vocab::{DecisionKind, Mode, Seat};
use mtg_bots_contract::{ContractError, ENCODER_VERSION};
use mtg_encode::synthetic::{SeatCell, SyntheticDeck};
use mtg_encode::{
    episode_batch, Checkpoint, Cloned, EncodeError, EncodedDecision, EpisodeWriter,
    ReferenceEncoder,
};

use crate::support::generator;

const STORM_MIRROR: SeatCell = SeatCell {
    play: SyntheticDeck::RubyStorm,
    draw: SyntheticDeck::RubyStorm,
};
const STEPS: u32 = 5;
const RUN_ID: &str = "wp3-test";
const UPDATE: u64 = 42;
const LOGP: f32 = -0.25;
const VALUE: f32 = 0.5;
const CHOSEN: CandidateIndex = CandidateIndex(1);

fn decision(seed: u32, kind: DecisionKind) -> EncodedDecision {
    let sample = generator().sample_with(u64::from(seed), STORM_MIRROR, kind);
    let mut point = sample.point.clone();
    EncodedDecision::new(
        &ReferenceEncoder,
        &sample.view,
        &mut point,
        sample.deck,
        seed,
    )
    .expect("encodes")
}

fn storm_deck() -> DeckId {
    generator().book().deck(SyntheticDeck::RubyStorm).id
}

fn game() -> EpisodeGame {
    EpisodeGame {
        id: EpisodeId([7; 16]),
        game_seed: 1,
        policy_seed: 2,
        seat: Seat::Play,
        deck: storm_deck(),
        opponent_deck: storm_deck(),
        opponent: Opponent::bot("purposeful", "82d07dd").expect("a valid bot"),
    }
}

fn metadata(mode: Mode) -> ShardMetadata {
    ShardMetadata {
        engine_commit: "82d07dd".to_owned(),
        macro_version: 1,
        run_id: RUN_ID.to_owned(),
        actor_id: "actor-0".to_owned(),
        mode,
    }
}

fn cloned_writer() -> EpisodeWriter<Cloned> {
    let mut writer = EpisodeWriter::new(game(), Cloned);
    for step in 0..STEPS {
        writer
            .push(decision(step, DecisionKind::YesNo), CHOSEN)
            .expect("a valid decision");
    }
    writer
}

#[test]
fn a_cloned_episode_round_trips_through_a_shard() {
    let episode = cloned_writer()
        .finish(EpisodeEnd::Terminal(Outcome::Win))
        .expect("valid")
        .expect("not empty");
    assert!(matches!(episode.steps(), Steps::Cloned(_)));
    let mut writer = ShardWriter::new(Vec::new(), metadata(Mode::BehaviorCloning)).expect("opens");
    writer.write(&episode).expect("writes");
    let bytes = writer.finish().expect("finishes");
    let reader = ShardReader::new(bytes.as_slice()).expect("reads");
    let episodes: Vec<_> = reader.collect::<Result<_, _>>().expect("decodes");
    assert_eq!(episodes, vec![episode]);
}

#[test]
fn a_policy_episode_keeps_its_checkpoint_logp_and_value() {
    let checkpoint = CheckpointId::new(RUN_ID, UPDATE).expect("valid");
    let mut writer = EpisodeWriter::new(game(), Checkpoint(checkpoint.clone()));
    for step in 0..STEPS {
        writer
            .push(
                decision(step, DecisionKind::Mulligan),
                CHOSEN,
                LOGP,
                Some(VALUE),
            )
            .expect("a valid decision");
    }
    assert_eq!(writer.len(), usize::try_from(STEPS).expect("small"));
    let episode = writer
        .finish(EpisodeEnd::TurnCap)
        .expect("valid")
        .expect("not empty");
    assert_eq!(episode.policy_version(), Some(UPDATE));
    let Steps::Policy {
        checkpoint: kept,
        steps,
    } = episode.steps()
    else {
        panic!("a policy episode");
    };
    assert_eq!(*kept, checkpoint);
    assert!(steps
        .iter()
        .all(|step| step.logp == LOGP && step.value == Some(VALUE)));
}

#[test]
fn the_episode_batch_carries_the_encoder_version() {
    let episode = cloned_writer()
        .finish(EpisodeEnd::Terminal(Outcome::Loss))
        .expect("valid")
        .expect("not empty");
    let batch = episode_batch(&episode, &metadata(Mode::BehaviorCloning)).expect("builds");
    assert_eq!(batch.num_rows(), usize::try_from(STEPS).expect("small"));
    let schema = batch.schema();
    assert_eq!(
        schema.metadata().get(stamp_key::ENCODER_VERSION),
        Some(&ENCODER_VERSION.to_string())
    );
}

#[test]
fn a_seat_with_no_decisions_writes_no_episode() {
    let writer = EpisodeWriter::new(game(), Cloned);
    assert!(writer
        .finish(EpisodeEnd::Terminal(Outcome::Draw))
        .expect("valid")
        .is_none());
}

#[test]
fn a_decision_out_of_game_step_order_fails_at_push() {
    let mut writer = EpisodeWriter::new(game(), Cloned);
    writer
        .push(decision(3, DecisionKind::YesNo), CHOSEN)
        .expect("valid");
    let error = writer
        .push(decision(3, DecisionKind::YesNo), CHOSEN)
        .expect_err("repeats game_step 3");
    assert!(matches!(
        error,
        EncodeError::GameStepOrder {
            previous: 3,
            game_step: 3
        }
    ));
}

#[test]
fn a_decision_for_another_deck_fails_at_push() {
    let mut game = game();
    game.deck = generator().book().deck(SyntheticDeck::EsperGoryos).id;
    let mut writer = EpisodeWriter::new(game, Cloned);
    let error = writer
        .push(decision(0, DecisionKind::YesNo), CHOSEN)
        .expect_err("the row plays Ruby Storm");
    assert!(matches!(error, EncodeError::DeckMismatch { .. }));
}

#[test]
fn an_action_outside_the_candidates_fails_at_push() {
    let mut writer = EpisodeWriter::new(game(), Cloned);
    let error = writer
        .push(decision(0, DecisionKind::YesNo), CandidateIndex(2))
        .expect_err("a yes or no point has two candidates");
    assert!(matches!(
        error,
        EncodeError::Contract(ContractError::ActionOutOfRange { .. })
    ));
}
