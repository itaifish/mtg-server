//! The `observations` bytes of an `ActRequest`: an Arrow IPC stream with one
//! record batch of observation rows, and the compatibility stamp as schema
//! metadata. The inference service rejects a stream whose stamp does not
//! match the tables it was built with.

use std::sync::Arc;

use arrow_ipc::reader::StreamReader;
use arrow_ipc::writer::StreamWriter;
use arrow_schema::Schema;

use crate::batch::{batch_to_observations, observations_to_batch};
use crate::error::ContractError;
use crate::ids::Tables;
use crate::metadata::{check_stamp, stamp_metadata};
use crate::schema::observation_schema;
use crate::stamp::Stamp;
use crate::tensors::ObsRow;

pub fn encode_observations(rows: &[ObsRow]) -> Result<Vec<u8>, ContractError> {
    let schema = Arc::new(Schema::new_with_metadata(
        observation_schema().fields().clone(),
        stamp_metadata(&Stamp::local()),
    ));
    let batch = observations_to_batch(rows)?.with_schema(schema.clone())?;
    let mut writer = StreamWriter::try_new(Vec::new(), &schema)?;
    writer.write(&batch)?;
    writer.finish()?;
    Ok(writer.into_inner()?)
}

/// Reads the rows of one request, and rejects a stream with another stamp
/// or with other than one record batch.
pub fn decode_observations(bytes: &[u8], tables: &Tables) -> Result<Vec<ObsRow>, ContractError> {
    let mut reader = StreamReader::try_new(bytes, None)?;
    check_stamp(reader.schema().metadata(), tables)?;
    let batch = reader.next().ok_or(ContractError::NoBatch)??;
    if reader.next().is_some() {
        return Err(ContractError::ExtraBatch);
    }
    batch_to_observations(&batch)
}
