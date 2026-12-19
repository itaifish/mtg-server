//! The observation rows of an `ActRequest` and the stamp they carry.

use arrow_ipc::reader::StreamReader;
use mtg_bots_contract::batch::batch_to_observations;
use mtg_bots_contract::ids::Tables;
use mtg_bots_contract::metadata::check_stamp;
use mtg_bots_contract::stamp::Stamp;
use mtg_bots_contract::tensors::ObsRow;
use mtg_bots_contract::ContractError;

#[derive(Debug, Clone, PartialEq)]
pub struct Observations {
    pub stamp: Stamp,
    pub rows: Vec<ObsRow>,
}

/// Reads one record batch of rows and the stamp from the stream's schema
/// metadata, and rejects a stamp the compiled tables do not accept.
pub fn decode(bytes: &[u8], tables: &Tables) -> Result<Observations, ContractError> {
    let mut reader = StreamReader::try_new(bytes, None)?;
    let stamp = check_stamp(reader.schema().metadata(), tables)?;
    let batch = reader.next().ok_or(ContractError::NoBatch)??;
    if reader.next().is_some() {
        return Err(ContractError::ExtraBatch);
    }
    Ok(Observations {
        stamp,
        rows: batch_to_observations(&batch)?,
    })
}
