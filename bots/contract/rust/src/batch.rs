//! One episode as one Arrow record batch, one row per decision. The columns
//! that repeat an episode-wide fact on every row are written from `Episode`
//! and checked row by row on read, so a batch that disagrees with itself is
//! rejected.

use std::iter::repeat_n;
use std::sync::Arc;

use arrow_array::builder::FixedSizeBinaryBuilder;
use arrow_array::cast::AsArray;
use arrow_array::types::{Float32Type, UInt16Type, UInt32Type, UInt64Type, UInt8Type};
use arrow_array::{
    Array, ArrayRef, ArrowPrimitiveType, BooleanArray, Float32Array, PrimitiveArray, RecordBatch,
    StringArray, UInt16Array, UInt32Array, UInt64Array, UInt8Array,
};

use crate::columns::{batch_column, observation_columns, read_observations};
use crate::constants::{column, EPISODE_ID_BYTES, LIST_SHA256_BYTES};
use crate::episode::{
    CheckpointId, Decision, Episode, EpisodeEnd, EpisodeGame, EpisodeId, Opponent, PolicyStep,
    Steps,
};
use crate::error::ContractError;
use crate::ids::DeckId;
use crate::labels::{ListHash, PrivilegedLabels};
use crate::schema::{observation_schema, trajectory_schema};
use crate::tensors::ObsRow;
use crate::view::CandidateIndex;
use crate::vocab::{DecisionKind, Seat, Vocabulary};

const NOT_LAST_REWARD: f32 = 0.0;

fn fixed_binary(
    name: &'static str,
    width: usize,
    value: &[u8],
    rows: usize,
) -> Result<ArrayRef, ContractError> {
    let mut builder = FixedSizeBinaryBuilder::with_capacity(
        rows,
        i32::try_from(width).map_err(|_| ContractError::ColumnType(name))?,
    );
    for _ in 0..rows {
        builder.append_value(value)?;
    }
    Ok(Arc::new(builder.finish()))
}

fn presets(preset: Option<DeckId>, rows: usize) -> ArrayRef {
    Arc::new(repeat_n(preset.map(|deck| deck.0), rows).collect::<UInt16Array>())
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
    let at_last = |value: bool| {
        (0..rows)
            .map(move |row| Some(row == last && value))
            .collect::<BooleanArray>()
    };

    let labels = &game.labels;
    let step_numbers: UInt32Array = (0..rows)
        .map(|row| u32::try_from(row).map_err(|_| ContractError::ColumnType(column::STEP)))
        .collect::<Result<_, _>>()?;
    let checkpoint = steps.checkpoint().map(ToString::to_string);

    let mut columns: Vec<(&'static str, ArrayRef)> = vec![
        (
            column::EPISODE_ID,
            fixed_binary(column::EPISODE_ID, EPISODE_ID_BYTES, &game.id.0, rows)?,
        ),
        (
            column::SEAT,
            Arc::new(repeat_n(game.seat.code(), rows).collect::<UInt8Array>()),
        ),
        (column::STEP, Arc::new(step_numbers)),
        (
            column::GAME_STEP,
            Arc::new(
                decisions
                    .iter()
                    .map(|decision| decision.game_step())
                    .collect::<UInt32Array>(),
            ),
        ),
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
            column::LIST_SHA256,
            fixed_binary(
                column::LIST_SHA256,
                LIST_SHA256_BYTES,
                &labels.list_sha256.0,
                rows,
            )?,
        ),
        (
            column::OPPONENT_LIST_SHA256,
            fixed_binary(
                column::OPPONENT_LIST_SHA256,
                LIST_SHA256_BYTES,
                &labels.opponent_list_sha256.0,
                rows,
            )?,
        ),
        (column::PRESET_DECK_ID, presets(labels.preset, rows)),
        (
            column::OPPONENT_PRESET_DECK_ID,
            presets(labels.opponent_preset, rows),
        ),
        (
            column::GAME_SEED,
            Arc::new(repeat_n(game.game_seed, rows).collect::<UInt64Array>()),
        ),
        (
            column::POLICY_SEED,
            Arc::new(repeat_n(game.policy_seed, rows).collect::<UInt64Array>()),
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
            Arc::new(at_last(matches!(end, EpisodeEnd::Terminal(_)))),
        ),
        (
            column::TURN_CAP,
            Arc::new(at_last(end == EpisodeEnd::TurnCap)),
        ),
        (
            column::POLICY_VERSION,
            Arc::new(repeat_n(episode.policy_version(), rows).collect::<UInt64Array>()),
        ),
        (
            column::CHECKPOINT_ID,
            Arc::new(repeat_n(checkpoint.as_deref(), rows).collect::<StringArray>()),
        ),
        (
            column::OPPONENT,
            Arc::new(repeat_n(Some(game.opponent.to_string()), rows).collect::<StringArray>()),
        ),
    ];
    let schema = trajectory_schema();
    columns.extend(observation_columns(
        &schema,
        decisions.iter().map(|decision| decision.obs()),
    )?);
    let ordered: Vec<ArrayRef> = schema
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
        .collect::<Result<_, _>>()?;
    Ok(RecordBatch::try_new(schema, ordered)?)
}

/// The record batch of observation rows only, with the observation schema.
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
fn constant<T: PartialEq>(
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

fn strings<'a>(
    batch: &'a RecordBatch,
    name: &'static str,
) -> Result<&'a StringArray, ContractError> {
    batch_column(batch, name)?
        .as_string_opt::<i32>()
        .ok_or(ContractError::ColumnType(name))
}

fn list_hash(batch: &RecordBatch, name: &'static str) -> Result<ListHash, ContractError> {
    let hashes = batch_column(batch, name)?
        .as_fixed_size_binary_opt()
        .ok_or(ContractError::ColumnType(name))?;
    if hashes.null_count() > 0 {
        return Err(ContractError::ColumnType(name));
    }
    let hash: [u8; LIST_SHA256_BYTES] =
        constant(name, hashes.iter().map(Option::unwrap_or_default))?
            .try_into()
            .map_err(|_| ContractError::ColumnType(name))?;
    Ok(ListHash(hash))
}

fn preset(batch: &RecordBatch, name: &'static str) -> Result<Option<DeckId>, ContractError> {
    Ok(constant(name, primitive::<UInt16Type>(batch, name)?.iter())?.map(DeckId))
}

fn end(batch: &RecordBatch) -> Result<EpisodeEnd, ContractError> {
    let last = batch.num_rows() - 1;
    let rewards = primitive::<Float32Type>(batch, column::REWARD)?.values();
    let terminal = boolean(batch, column::TERMINAL)?;
    let turn_cap = boolean(batch, column::TURN_CAP)?;
    if let Some(row) = (0..last).find(|row| rewards[*row] != NOT_LAST_REWARD) {
        return Err(ContractError::InconsistentColumn {
            column: column::REWARD,
            row,
        });
    }
    for (name, flags) in [(column::TERMINAL, terminal), (column::TURN_CAP, turn_cap)] {
        if let Some(row) = (0..last).find(|row| flags.value(*row)) {
            return Err(ContractError::InconsistentColumn { column: name, row });
        }
    }
    EpisodeEnd::from_flags(rewards[last], terminal.value(last), turn_cap.value(last))
}

fn steps(batch: &RecordBatch, decisions: Vec<Decision>) -> Result<Steps, ContractError> {
    let rows = batch.num_rows();
    let checkpoint_column = strings(batch, column::CHECKPOINT_ID)?;
    let checkpoint = constant(column::CHECKPOINT_ID, checkpoint_column.iter())?
        .map(str::parse::<CheckpointId>)
        .transpose()?;
    let logps = primitive::<Float32Type>(batch, column::BEHAVIOR_LOGP)?;
    let values = primitive::<Float32Type>(batch, column::VALUE)?;
    let versions = primitive::<UInt64Type>(batch, column::POLICY_VERSION)?;
    let version = constant(column::POLICY_VERSION, versions.iter())?;
    if version != checkpoint.as_ref().map(CheckpointId::policy_version) {
        return Err(ContractError::InconsistentColumn {
            column: column::POLICY_VERSION,
            row: 0,
        });
    }
    let Some(checkpoint) = checkpoint else {
        if let Some(row) = (0..rows).find(|row| logps.is_valid(*row) || values.is_valid(*row)) {
            return Err(ContractError::InconsistentColumn {
                column: column::BEHAVIOR_LOGP,
                row,
            });
        }
        return Ok(Steps::Cloned(decisions));
    };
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
    Ok(Steps::Policy { checkpoint, steps })
}

/// Reads one episode, and rejects a batch whose rows disagree about an
/// episode-wide fact or whose last row does not end the episode.
pub fn batch_to_episode(batch: &RecordBatch) -> Result<Episode, ContractError> {
    let rows = batch.num_rows();
    if rows == 0 {
        return Err(ContractError::EmptyEpisode);
    }
    if batch.schema().fields() != trajectory_schema().fields() {
        return Err(ContractError::SchemaMismatch);
    }
    let ids = batch_column(batch, column::EPISODE_ID)?
        .as_fixed_size_binary_opt()
        .ok_or(ContractError::ColumnType(column::EPISODE_ID))?;
    let id: [u8; EPISODE_ID_BYTES] = constant(
        column::EPISODE_ID,
        ids.iter().map(Option::unwrap_or_default),
    )?
    .try_into()
    .map_err(|_| ContractError::ColumnType(column::EPISODE_ID))?;
    let labels = PrivilegedLabels {
        list_sha256: list_hash(batch, column::LIST_SHA256)?,
        opponent_list_sha256: list_hash(batch, column::OPPONENT_LIST_SHA256)?,
        preset: preset(batch, column::PRESET_DECK_ID)?,
        opponent_preset: preset(batch, column::OPPONENT_PRESET_DECK_ID)?,
    };
    let seat = Seat::from_code(constant(
        column::SEAT,
        primitive::<UInt8Type>(batch, column::SEAT)?
            .values()
            .iter()
            .copied(),
    )?)?;
    let game_seed = constant(
        column::GAME_SEED,
        primitive::<UInt64Type>(batch, column::GAME_SEED)?
            .values()
            .iter()
            .copied(),
    )?;
    let policy_seed = constant(
        column::POLICY_SEED,
        primitive::<UInt64Type>(batch, column::POLICY_SEED)?
            .values()
            .iter()
            .copied(),
    )?;
    let opponent: Opponent = constant(column::OPPONENT, strings(batch, column::OPPONENT)?.iter())?
        .ok_or(ContractError::ColumnType(column::OPPONENT))?
        .parse()?;

    let step_numbers = primitive::<UInt32Type>(batch, column::STEP)?.values();
    if let Some(row) = (0..rows).find(|row| usize::try_from(step_numbers[*row]).ok() != Some(*row))
    {
        return Err(ContractError::InconsistentColumn {
            column: column::STEP,
            row,
        });
    }
    let end = end(batch)?;

    let game_steps = primitive::<UInt32Type>(batch, column::GAME_STEP)?.values();
    let turns = primitive::<UInt16Type>(batch, column::TURN)?.values();
    let kinds = primitive::<UInt8Type>(batch, column::DECISION_KIND)?.values();
    let actions = primitive::<UInt16Type>(batch, column::ACTION)?.values();
    let decisions: Vec<Decision> = read_observations(batch)?
        .into_iter()
        .enumerate()
        .map(|(row, obs)| {
            Decision::new(
                game_steps[row],
                turns[row],
                DecisionKind::from_code(kinds[row])?,
                obs,
                CandidateIndex(actions[row]),
            )
        })
        .collect::<Result<_, ContractError>>()?;
    let game = EpisodeGame {
        id: EpisodeId(id),
        game_seed,
        policy_seed,
        seat,
        labels,
        opponent,
    };
    Episode::new(game, steps(batch, decisions)?, end)
}
