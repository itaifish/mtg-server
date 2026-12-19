//! Shard files: Arrow IPC streams with zstd buffer compression, one record
//! batch per episode, and the shard facts in the schema metadata.

use std::io::{Read, Write};
use std::sync::Arc;

use arrow_ipc::reader::StreamReader;
use arrow_ipc::writer::{IpcWriteOptions, StreamWriter};
use arrow_ipc::CompressionType;
use arrow_schema::{Schema, SchemaRef};

use crate::batch::{batch_to_episode, episode_to_batch};
use crate::episode::Episode;
use crate::error::ContractError;
use crate::ids::Tables;
use crate::metadata::ShardMetadata;
use crate::schema::trajectory_schema;
use crate::vocab::Vocabulary;

fn shard_schema(metadata: &ShardMetadata) -> SchemaRef {
    Arc::new(Schema::new_with_metadata(
        trajectory_schema().fields().clone(),
        metadata.to_map(),
    ))
}

pub struct ShardWriter<W: Write> {
    writer: StreamWriter<W>,
    schema: SchemaRef,
    metadata: ShardMetadata,
}

impl<W: Write> ShardWriter<W> {
    pub fn new(sink: W, metadata: ShardMetadata) -> Result<Self, ContractError> {
        let schema = shard_schema(&metadata);
        let options =
            IpcWriteOptions::default().try_with_compression(Some(CompressionType::ZSTD))?;
        let writer = StreamWriter::try_new_with_options(sink, &schema, options)?;
        Ok(Self {
            writer,
            schema,
            metadata,
        })
    }

    /// Writes one complete episode. A shard never holds part of an episode.
    pub fn write(&mut self, episode: &Episode) -> Result<(), ContractError> {
        if !self.metadata.mode.accepts(episode.steps()) {
            return Err(ContractError::ModeMismatch {
                mode: self.metadata.mode.name(),
            });
        }
        let batch = episode_to_batch(episode)?.with_schema(self.schema.clone())?;
        Ok(self.writer.write(&batch)?)
    }

    /// Writes the end-of-stream marker and returns the sink.
    pub fn finish(mut self) -> Result<W, ContractError> {
        self.writer.finish()?;
        Ok(self.writer.into_inner()?)
    }
}

pub struct ShardReader<R: Read> {
    reader: StreamReader<R>,
    metadata: ShardMetadata,
}

impl<R: Read> ShardReader<R> {
    /// Opens a shard, and rejects one whose stamp the compiled tables do not
    /// accept.
    pub fn new(source: R) -> Result<Self, ContractError> {
        Self::with_tables(source, Tables::embedded())
    }

    pub fn with_tables(source: R, tables: &Tables) -> Result<Self, ContractError> {
        let reader = StreamReader::try_new(source, None)?;
        let metadata = ShardMetadata::from_map(reader.schema().metadata(), tables)?;
        Ok(Self { reader, metadata })
    }

    pub fn metadata(&self) -> &ShardMetadata {
        &self.metadata
    }
}

impl<R: Read> Iterator for ShardReader<R> {
    type Item = Result<Episode, ContractError>;

    fn next(&mut self) -> Option<Self::Item> {
        let batch = self.reader.next()?;
        let mode = self.metadata.mode;
        Some(
            batch
                .map_err(ContractError::from)
                .and_then(|batch| batch_to_episode(&batch))
                .and_then(|episode| {
                    if mode.accepts(episode.steps()) {
                        Ok(episode)
                    } else {
                        Err(ContractError::ModeMismatch { mode: mode.name() })
                    }
                }),
        )
    }
}
