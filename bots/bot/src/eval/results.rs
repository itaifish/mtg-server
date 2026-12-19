//! Evaluation result files: Parquet with one row per game, in the schema
//! `bots/eval/mtg_eval/records.py` reads (`RESULT_SCHEMA`) and
//! `bots/eval/FORMATS.md` documents.

use std::fs::{self, File};
use std::path::Path;
use std::sync::Arc;

use arrow_array::{ArrayRef, RecordBatch, StringArray, UInt16Array, UInt32Array, UInt64Array};
use arrow_schema::{DataType, Field, Schema, SchemaRef};
use parquet::arrow::ArrowWriter;
use parquet::basic::{Compression, ZstdLevel};
use parquet::file::properties::WriterProperties;
use thiserror::Error;

pub mod column {
    pub const EVAL_ID: &str = "eval_id";
    pub const PLAY_DECK: &str = "play_deck";
    pub const DRAW_DECK: &str = "draw_deck";
    pub const BUNDLE: &str = "bundle";
    pub const GAME_SEED: &str = "game_seed";
    pub const PLAY_PLAYER: &str = "play_player";
    pub const DRAW_PLAYER: &str = "draw_player";
    pub const RESULT: &str = "result";
    pub const TURNS: &str = "turns";
    pub const PLAY_DECISIONS: &str = "play_decisions";
    pub const DRAW_DECISIONS: &str = "draw_decisions";
    pub const REFUSALS: &str = "refusals";
    pub const ORACLE_FAULTS: &str = "oracle_faults";
}

const PARTIAL_SUFFIX: &str = "partial";

/// `mtg_eval.scores.GameResult`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameResult {
    PlayWin,
    DrawWin,
    Draw,
    /// The game reached the turn cap.
    Timeout,
}

const RESULT_NAMES: [(GameResult, &str); 4] = [
    (GameResult::PlayWin, "play_win"),
    (GameResult::DrawWin, "draw_win"),
    (GameResult::Draw, "draw"),
    (GameResult::Timeout, "timeout"),
];

impl GameResult {
    pub fn name(self) -> &'static str {
        RESULT_NAMES
            .iter()
            .find(|(result, _)| *result == self)
            .map(|(_, name)| *name)
            .expect("RESULT_NAMES lists every result")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameRecord {
    pub eval_id: String,
    pub play_deck: u16,
    pub draw_deck: u16,
    pub bundle: u32,
    pub game_seed: u64,
    pub play_player: String,
    pub draw_player: String,
    pub result: GameResult,
    pub turns: u16,
    pub play_decisions: u32,
    pub draw_decisions: u32,
    pub refusals: u32,
    pub oracle_faults: u32,
}

#[derive(Debug, Error)]
pub enum ResultsError {
    #[error("cannot write {path}: {message}")]
    Write { path: String, message: String },
}

pub fn result_schema() -> SchemaRef {
    let field = |name: &str, data_type: DataType| Field::new(name, data_type, false);
    Arc::new(Schema::new(vec![
        field(column::EVAL_ID, DataType::Utf8),
        field(column::PLAY_DECK, DataType::UInt16),
        field(column::DRAW_DECK, DataType::UInt16),
        field(column::BUNDLE, DataType::UInt32),
        field(column::GAME_SEED, DataType::UInt64),
        field(column::PLAY_PLAYER, DataType::Utf8),
        field(column::DRAW_PLAYER, DataType::Utf8),
        field(column::RESULT, DataType::Utf8),
        field(column::TURNS, DataType::UInt16),
        field(column::PLAY_DECISIONS, DataType::UInt32),
        field(column::DRAW_DECISIONS, DataType::UInt32),
        field(column::REFUSALS, DataType::UInt32),
        field(column::ORACLE_FAULTS, DataType::UInt32),
    ]))
}

fn strings(records: &[GameRecord], value: impl Fn(&GameRecord) -> &str) -> ArrayRef {
    Arc::new(StringArray::from_iter_values(records.iter().map(value)))
}

pub fn records_batch(records: &[GameRecord]) -> RecordBatch {
    let u16s = |value: fn(&GameRecord) -> u16| -> ArrayRef {
        Arc::new(UInt16Array::from_iter_values(records.iter().map(value)))
    };
    let u32s = |value: fn(&GameRecord) -> u32| -> ArrayRef {
        Arc::new(UInt32Array::from_iter_values(records.iter().map(value)))
    };
    let columns: Vec<ArrayRef> = vec![
        strings(records, |record| &record.eval_id),
        u16s(|record| record.play_deck),
        u16s(|record| record.draw_deck),
        u32s(|record| record.bundle),
        Arc::new(UInt64Array::from_iter_values(
            records.iter().map(|record| record.game_seed),
        )),
        strings(records, |record| &record.play_player),
        strings(records, |record| &record.draw_player),
        strings(records, |record| record.result.name()),
        u16s(|record| record.turns),
        u32s(|record| record.play_decisions),
        u32s(|record| record.draw_decisions),
        u32s(|record| record.refusals),
        u32s(|record| record.oracle_faults),
    ];
    RecordBatch::try_new(result_schema(), columns).expect("every column matches the result schema")
}

/// Writes the records as one zstd-compressed Parquet file. The file is
/// written beside `path` and renamed into place.
pub fn write_records(path: &Path, records: &[GameRecord]) -> Result<(), ResultsError> {
    let failed = |message: String| ResultsError::Write {
        path: path.display().to_string(),
        message,
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| failed(error.to_string()))?;
    }
    let partial = path.with_extension(PARTIAL_SUFFIX);
    let file = File::create(&partial).map_err(|error| failed(error.to_string()))?;
    let properties = WriterProperties::builder()
        .set_compression(Compression::ZSTD(ZstdLevel::default()))
        .build();
    let mut writer = ArrowWriter::try_new(file, result_schema(), Some(properties))
        .map_err(|error| failed(error.to_string()))?;
    writer
        .write(&records_batch(records))
        .map_err(|error| failed(error.to_string()))?;
    writer.close().map_err(|error| failed(error.to_string()))?;
    fs::rename(&partial, path).map_err(|error| failed(error.to_string()))
}
