//! One episode as one Arrow record batch, one row per decision. The columns
//! that repeat an episode-wide fact on every row are written from `Episode`
//! and checked row by row on read, so a batch that disagrees with itself is
//! rejected.

use std::iter::repeat_n;
use std::sync::Arc;

use arrow_array::builder::FixedSizeBinaryBuilder;
use arrow_array::cast::AsArray;
use arrow_array::types::{Float32Type, Int32Type, UInt16Type, UInt32Type, UInt64Type, UInt8Type};
use arrow_array::{
    Array, ArrayRef, ArrowPrimitiveType, BooleanArray, DictionaryArray, Float32Array,
    PrimitiveArray, RecordBatch, StringArray, UInt16Array, UInt32Array, UInt64Array, UInt8Array,
};

use crate::columns::{batch_column, observation_columns, read_observations};
use crate::constants::{column, EPISODE_ID_BYTES};
use crate::episode::{
    CheckpointId, Decision, Episode, EpisodeEnd, EpisodeGame, EpisodeId, PolicyStep, Steps,
};
use crate::error::ContractError;
use crate::ids::DeckId;
use crate::schema::{observation_schema, trajectory_schema};
use crate::tensors::ObsRow;
use crate::view::CandidateIndex;
use crate::vocab::{DecisionKind, Seat, Vocabulary};

const NOT_LAST_REWARD: f32 = 0.0;

fn checkpoint_column(checkpoint: Option<&CheckpointId>, rows: usize) -> ArrayRef {
    let id = checkpoint.map(ToString::to_string);
    let array: DictionaryArray<Int32Type> = repeat_n(id.as_deref(), rows).collect();
    Arc::new(array)
}

/// The record batch of one episode, with the trajectory schema and no
/// metadata.
pub fn episode_to_batch(episode: &Episode) -> Result<RecordBatch, ContractError> {
    let game = episode.game();
    let steps = episode.steps();
    let rows = steps.len();
    let last = rows - 1;
    let decisions: Vec<&Decision> = steps.decisions().collect();
    let (logps, values): (Vec<Option<f32>>, Vec<Option<f32>>) = match steps {
        Steps::Cloned(_) => (vec![None; rows], vec![None; rows]),
        Steps::Policy { steps, .. } => steps
            .iter()
            .map(|step| (Some(step.logp), step.value))
            .unzip(),
    };
    let end = episode.end();
    let at_last = |row: usize, value: bool| row == last && value;

    let mut ids = FixedSizeBinaryBuilder::with_capacity(
        rows,
        i32::try_from(EPISODE_ID_BYTES).expect("16 fits an i32"),
    );
    for _ in 0..rows {
        ids.append_value(game.id.0)?;
    }
    let step_numbers: Result<UInt32Array, ContractError> = (0..rows)
        .map(|row| u32::try_from(row).map_err(|_| ContractError::ColumnType(column::STEP)))
        .collect();

    let mut columns: Vec<(&'static str, ArrayRef)> = vec![
        (column::EPISODE_ID, Arc::new(ids.finish())),
        (
            column::SEAT,
            Arc::new(repeat_n(game.seat.code(), rows).collect::<UInt8Array>()),
        ),
        (column::STEP, Arc::new(step_numbers?)),
        (
            column::TURN,
            Arc::new(
                decisions
                    .iter()
                    .map(|decision| decision.turn())
                    .collect::<UInt16Array>(),
            ),
        ),
        (
            column::DECISION_KIND,
            Arc::new(
                decisions
                    .iter()
                    .map(|decision| decision.kind().code())
                    .collect::<UInt8Array>(),
            ),
        ),
        (
            column::OPPONENT_DECK_ID,
            Arc::new(repeat_n(game.opponent_deck.0, rows).collect::<UInt16Array>()),
        ),
        (
            column::SEED,
            Arc::new(repeat_n(game.seed, rows).collect::<UInt64Array>()),
        ),
        (
            column::ACTION,
            Arc::new(
                decisions
                    .iter()
                    .map(|decision| decision.action().0)
                    .collect::<UInt16Array>(),
            ),
        ),
        (column::BEHAVIOR_LOGP, Arc::new(Float32Array::from(logps))),
        (column::VALUE, Arc::new(Float32Array::from(values))),
        (
            column::REWARD,
            Arc::new(
                (0..rows)
                    .map(|row| {
                        if row == last {
                            end.reward()
                        } else {
                            NOT_LAST_REWARD
                        }
                    })
                    .collect::<Float32Array>(),
            ),
        ),
        (
            column::TERMINAL,
            Arc::new(
                (0..rows)
                    .map(|row| Some(at_last(row, matches!(end, EpisodeEnd::Terminal(_)))))
                    .collect::<BooleanArray>(),
            ),
        ),
        (
            column::TRUNCATED,
            Arc::new(
                (0..rows)
                    .map(|row| Some(at_last(row, end == EpisodeEnd::Truncated)))
                    .collect::<BooleanArray>(),
            ),
        ),
        (
            column::POLICY_VERSION,
            Arc::new(repeat_n(episode.policy_version(), rows).collect::<UInt64Array>()),
        ),
        (
            column::CHECKPOINT_ID,
            checkpoint_column(steps.checkpoint(), rows),
        ),
        (
            column::OPPONENT_CHECKPOINT_ID,
            checkpoint_column(game.opponent_checkpoint.as_ref(), rows),
        ),
    ];
    let schema = trajectory_schema();
    columns.extend(observation_columns(
        &schema,
        decisions.iter().map(|decision| decision.obs()),
    )?);
    let ordered: Result<Vec<ArrayRef>, ContractError> = schema
        .fields()
        .iter()
        .map(|field| {
            columns
                .iter()
                .find(|(name, _)| *name == field.name())
                .map(|(_, array)| array.clone())
                .ok_or_else(|| ContractError::UnknownName {
                    vocabulary: "column",
                    name: field.name().clone(),
                })
        })
        .collect();
    Ok(RecordBatch::try_new(schema, ordered?)?)
}

/// The record batch `ActRequest` carries: observation rows only.
pub fn observations_to_batch(rows: &[ObsRow]) -> Result<RecordBatch, ContractError> {
    let schema = observation_schema();
    let columns = observation_columns(&schema, rows.iter())?;
    Ok(RecordBatch::try_new(
        schema,
        columns.into_iter().map(|(_, array)| array).collect(),
    )?)
}

pub fn batch_to_observations(batch: &RecordBatch) -> Result<Vec<ObsRow>, ContractError> {
    read_observations(batch)
}

/// The one value a column holds on every row, or the first row that differs.
fn constant<T: PartialEq + Copy>(
    name: &'static str,
    values: impl Iterator<Item = T>,
) -> Result<T, ContractError> {
    let mut values = values.enumerate();
    let (_, first) = values.next().ok_or(ContractError::EmptyEpisode)?;
    match values.find(|(_, value)| *value != first) {
        Some((row, _)) => Err(ContractError::InconsistentColumn { column: name, row }),
        None => Ok(first),
    }
}

fn primitive<'a, T: ArrowPrimitiveType>(
    batch: &'a RecordBatch,
    name: &'static str,
) -> Result<&'a PrimitiveArray<T>, ContractError> {
    batch_column(batch, name)?
        .as_primitive_opt::<T>()
        .ok_or(ContractError::ColumnType(name))
}

fn boolean<'a>(
    batch: &'a RecordBatch,
    name: &'static str,
) -> Result<&'a BooleanArray, ContractError> {
    batch_column(batch, name)?
        .as_boolean_opt()
        .ok_or(ContractError::ColumnType(name))
}

fn checkpoints(
    batch: &RecordBatch,
    name: &'static str,
) -> Result<Option<CheckpointId>, ContractError> {
    let array = batch_column(batch, name)?
        .as_dictionary_opt::<Int32Type>()
        .ok_or(ContractError::ColumnType(name))?;
    let strings = array
        .values()
        .as_any()
        .downcast_ref::<StringArray>()
        .ok_or(ContractError::ColumnType(name))?;
    let id = constant(name, array.keys().iter())?;
    id.map(|key| {
        let key = usize::try_from(key).map_err(|_| ContractError::ColumnType(name))?;
        strings.value(key).parse()
    })
    .transpose()
}

/// Reads one episode, and rejects a batch whose rows disagree about an
/// episode-wide fact or whose last row does not end the episode.
pub fn batch_to_episode(batch: &RecordBatch) -> Result<Episode, ContractError> {
    let rows = batch.num_rows();
    if rows == 0 {
        return Err(ContractError::EmptyEpisode);
    }
    if batch.schema().fields() != trajectory_schema().fields() {
        return Err(ContractError::ColumnType(column::EPISODE_ID));
    }
    let last = rows - 1;
    let ids = batch_column(batch, column::EPISODE_ID)?
        .as_fixed_size_binary_opt()
        .ok_or(ContractError::ColumnType(column::EPISODE_ID))?;
    let id: [u8; EPISODE_ID_BYTES] = constant(
        column::EPISODE_ID,
        ids.iter().map(|id| id.unwrap_or_default()),
    )?
    .try_into()
    .map_err(|_| ContractError::ColumnType(column::EPISODE_ID))?;
    let seat = Seat::from_code(constant(
        column::SEAT,
        primitive::<UInt8Type>(batch, column::SEAT)?
            .values()
            .iter()
            .copied(),
    )?)?;
    let opponent_deck = constant(
        column::OPPONENT_DECK_ID,
        primitive::<UInt16Type>(batch, column::OPPONENT_DECK_ID)?
            .values()
            .iter()
            .copied(),
    )?;
    let seed = constant(
        column::SEED,
        primitive::<UInt64Type>(batch, column::SEED)?
            .values()
            .iter()
            .copied(),
    )?;
    let policy_version = constant(
        column::POLICY_VERSION,
        primitive::<UInt64Type>(batch, column::POLICY_VERSION)?
            .values()
            .iter()
            .copied(),
    )?;
    let checkpoint = checkpoints(batch, column::CHECKPOINT_ID)?;
    let opponent_checkpoint = checkpoints(batch, column::OPPONENT_CHECKPOINT_ID)?;

    let steps_column = primitive::<UInt32Type>(batch, column::STEP)?.values();
    if let Some(row) = (0..rows).find(|row| usize::try_from(steps_column[*row]).ok() != Some(*row))
    {
        return Err(ContractError::InconsistentColumn {
            column: column::STEP,
            row,
        });
    }
    let rewards = primitive::<Float32Type>(batch, column::REWARD)?.values();
    let terminal = boolean(batch, column::TERMINAL)?;
    let truncated = boolean(batch, column::TRUNCATED)?;
    let flag_rows = |flags: &BooleanArray| (0..last).find(|row| flags.value(*row));
    if let Some(row) = (0..last).find(|row| rewards[*row] != NOT_LAST_REWARD) {
        return Err(ContractError::InconsistentColumn {
            column: column::REWARD,
            row,
        });
    }
    if let Some(row) = flag_rows(terminal) {
        return Err(ContractError::InconsistentColumn {
            column: column::TERMINAL,
            row,
        });
    }
    if let Some(row) = flag_rows(truncated) {
        return Err(ContractError::InconsistentColumn {
            column: column::TRUNCATED,
            row,
        });
    }
    let end = EpisodeEnd::from_flags(rewards[last], terminal.value(last), truncated.value(last))?;

    let observations = read_observations(batch)?;
    let turns = primitive::<UInt16Type>(batch, column::TURN)?.values();
    let kinds = primitive::<UInt8Type>(batch, column::DECISION_KIND)?.values();
    let actions = primitive::<UInt16Type>(batch, column::ACTION)?.values();
    let decisions: Vec<Decision> = observations
        .into_iter()
        .enumerate()
        .map(|(row, obs)| {
            Decision::new(
                turns[row],
                DecisionKind::from_code(kinds[row])?,
                obs,
                CandidateIndex(actions[row]),
            )
        })
        .collect::<Result<_, ContractError>>()?;
    let deck = DeckId(constant(
        column::DECK_ID,
        decisions.iter().map(|decision| decision.obs().deck().0),
    )?);

    let logps = primitive::<Float32Type>(batch, column::BEHAVIOR_LOGP)?;
    let values = primitive::<Float32Type>(batch, column::VALUE)?;
    let steps = match checkpoint {
        None => {
            let cloned_extra = (0..rows).find(|row| logps.is_valid(*row) || values.is_valid(*row));
            if let Some(row) = cloned_extra {
                return Err(ContractError::InconsistentColumn {
                    column: column::BEHAVIOR_LOGP,
                    row,
                });
            }
            Steps::Cloned(decisions)
        }
        Some(checkpoint) => {
            if let Some(row) = (0..rows).find(|row| logps.is_null(*row)) {
                return Err(ContractError::InconsistentColumn {
                    column: column::BEHAVIOR_LOGP,
                    row,
                });
            }
            let steps = decisions
                .into_iter()
                .enumerate()
                .map(|(row, decision)| PolicyStep {
                    decision,
                    logp: logps.value(row),
                    value: values.is_valid(row).then(|| values.value(row)),
                })
                .collect();
            Steps::Policy { checkpoint, steps }
        }
    };
    let game = EpisodeGame {
        id: EpisodeId(id),
        seed,
        seat,
        deck,
        opponent_deck: DeckId(opponent_deck),
        opponent_checkpoint,
    };
    let episode = Episode::new(game, steps, end)?;
    if episode.policy_version() != policy_version {
        return Err(ContractError::InconsistentColumn {
            column: column::POLICY_VERSION,
            row: 0,
        });
    }
    Ok(episode)
}
