//! The Arrow schemas, built from the column list in `schema.json`. The Python
//! package builds the same schemas from the same file. arrow-rs and pyarrow
//! lay out the schema flatbuffer differently, so the contract tests decode the
//! other language's committed schema message, encode it again here, and
//! compare those bytes with this crate's message.

use std::sync::{Arc, LazyLock};

use arrow_ipc::convert::try_fb_to_schema;
use arrow_ipc::root_as_message;
use arrow_ipc::writer::{DictionaryTracker, IpcDataGenerator, IpcWriteOptions};
use arrow_schema::{DataType, Field, Schema, SchemaRef};

use crate::error::ContractError;
use crate::spec::{spec, Column, ColumnType, Size, Spec};

/// The child field name pyarrow and arrow-rs both use for list items.
pub const LIST_ITEM: &str = "item";

const PRIMITIVES: [(&str, DataType); 8] = [
    ("bool", DataType::Boolean),
    ("uint8", DataType::UInt8),
    ("uint16", DataType::UInt16),
    ("uint32", DataType::UInt32),
    ("uint64", DataType::UInt64),
    ("int32", DataType::Int32),
    ("float32", DataType::Float32),
    ("utf8", DataType::Utf8),
];

fn primitive(name: &str) -> Result<DataType, ContractError> {
    PRIMITIVES
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, data_type)| data_type.clone())
        .ok_or_else(|| ContractError::UnknownName {
            vocabulary: "column type",
            name: name.to_owned(),
        })
}

fn size(spec: &Spec, size: &Size) -> Result<i32, ContractError> {
    let resolved = spec.size(size).ok_or_else(|| ContractError::UnknownName {
        vocabulary: "constant",
        name: format!("{size:?}"),
    })?;
    i32::try_from(resolved).map_err(|_| ContractError::UnknownName {
        vocabulary: "size",
        name: resolved.to_string(),
    })
}

fn item(data_type: DataType) -> Arc<Field> {
    Arc::new(Field::new(LIST_ITEM, data_type, false))
}

fn data_type(spec: &Spec, column_type: &ColumnType) -> Result<DataType, ContractError> {
    Ok(match column_type {
        ColumnType::Primitive(name) => primitive(name)?,
        ColumnType::FixedSizeBinary { fixed_size_binary } => {
            DataType::FixedSizeBinary(size(spec, fixed_size_binary)?)
        }
        ColumnType::List { list } => DataType::List(item(data_type(spec, list)?)),
        ColumnType::FixedSizeList { fixed_size_list } => DataType::FixedSizeList(
            item(data_type(spec, &fixed_size_list.item)?),
            size(spec, &fixed_size_list.size)?,
        ),
    })
}

fn field(spec: &Spec, column: &Column) -> Result<Field, ContractError> {
    Ok(Field::new(
        &column.name,
        data_type(spec, &column.column_type)?,
        column.nullable,
    ))
}

/// Builds the trajectory schema from a parsed `schema.json`.
pub fn build_trajectory_schema(spec: &Spec) -> Result<Schema, ContractError> {
    let fields: Result<Vec<Field>, ContractError> = spec
        .trajectory
        .columns
        .iter()
        .map(|column| field(spec, column))
        .collect();
    Ok(Schema::new(fields?))
}

/// Builds the observation schema: the trajectory columns `ActRequest` carries.
pub fn build_observation_schema(spec: &Spec) -> Result<Schema, ContractError> {
    let fields: Result<Vec<Field>, ContractError> = spec
        .observation
        .columns
        .iter()
        .map(|name| {
            let column = spec
                .column(name)
                .ok_or_else(|| ContractError::UnknownName {
                    vocabulary: "column",
                    name: name.clone(),
                })?;
            field(spec, column)
        })
        .collect();
    Ok(Schema::new(fields?))
}

/// Builds the parity golden schema: the observation columns, then the
/// expected outputs.
pub fn build_parity_schema(spec: &Spec) -> Result<Schema, ContractError> {
    let observation = build_observation_schema(spec)?;
    let extra = spec
        .parity
        .extra_columns
        .iter()
        .map(|column| field(spec, column));
    let fields: Vec<Field> = observation
        .fields()
        .iter()
        .map(|field| field.as_ref().clone())
        .map(Ok)
        .chain(extra)
        .collect::<Result<_, ContractError>>()?;
    Ok(Schema::new(fields))
}

static PARITY: LazyLock<SchemaRef> = LazyLock::new(|| {
    Arc::new(
        build_parity_schema(spec())
            .expect("the embedded schema.json builds; tests/schema_test.rs checks it"),
    )
});

static TRAJECTORY: LazyLock<SchemaRef> = LazyLock::new(|| {
    Arc::new(
        build_trajectory_schema(spec())
            .expect("the embedded schema.json builds; tests/schema_test.rs checks it"),
    )
});

static OBSERVATION: LazyLock<SchemaRef> = LazyLock::new(|| {
    Arc::new(
        build_observation_schema(spec())
            .expect("the embedded schema.json builds; tests/schema_test.rs checks it"),
    )
});

/// The trajectory schema with no metadata.
pub fn trajectory_schema() -> SchemaRef {
    TRAJECTORY.clone()
}

pub fn observation_schema() -> SchemaRef {
    OBSERVATION.clone()
}

pub fn parity_schema() -> SchemaRef {
    PARITY.clone()
}

/// The flatbuffer of the IPC schema message for `schema`, without the stream
/// framing.
pub fn schema_message(schema: &Schema) -> Vec<u8> {
    let mut tracker = DictionaryTracker::new(false);
    IpcDataGenerator {}
        .schema_to_bytes_with_dictionary_tracker(schema, &mut tracker, &IpcWriteOptions::default())
        .ipc_message
}

/// Decodes the flatbuffer of an IPC schema message. Trailing padding is
/// allowed.
pub fn decode_schema_message(bytes: &[u8]) -> Result<Schema, ContractError> {
    let message = root_as_message(bytes)
        .map_err(|error| ContractError::BadSchemaMessage(error.to_string()))?;
    let schema = message
        .header_as_schema()
        .ok_or_else(|| ContractError::BadSchemaMessage("not a schema message".to_owned()))?;
    Ok(try_fb_to_schema(schema)?)
}
