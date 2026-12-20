//! Arrow column builders and readers shared by the trajectory, observation
//! and parity batches.

use std::sync::Arc;

use arrow_array::cast::AsArray;
use arrow_array::types::{Float32Type, Int32Type};
use arrow_array::{
    Array, ArrayRef, ArrowPrimitiveType, FixedSizeListArray, Float32Array, Int32Array, ListArray,
    RecordBatch,
};
use arrow_buffer::OffsetBuffer;
use arrow_schema::{DataType, Field, Schema};

use crate::constants::{column, CAND_NUM, CAND_REFS, F_CAT, F_NUM};
use crate::error::ContractError;
use crate::ids::CardId;
use crate::parts::PartId;
use crate::tensors::{EncodedCandidate, ObsRow, Token, TokenIndex};
use crate::vocab::{CandKind, Vocabulary};

pub(crate) fn schema_field<'a>(
    schema: &'a Schema,
    name: &'static str,
) -> Result<&'a Field, ContractError> {
    schema
        .field_with_name(name)
        .map_err(|_| ContractError::MissingColumn(name))
}

pub(crate) fn batch_column<'a>(
    batch: &'a RecordBatch,
    name: &'static str,
) -> Result<&'a ArrayRef, ContractError> {
    batch
        .column_by_name(name)
        .ok_or(ContractError::MissingColumn(name))
}

/// A `List<FixedSizeList<T>>` column from the per-row list lengths and the
/// flattened values.
fn list_of_fixed(
    schema: &Schema,
    name: &'static str,
    lengths: Vec<usize>,
    values: ArrayRef,
) -> Result<ArrayRef, ContractError> {
    let DataType::List(outer) = schema_field(schema, name)?.data_type() else {
        return Err(ContractError::ColumnType(name));
    };
    let DataType::FixedSizeList(inner, size) = outer.data_type() else {
        return Err(ContractError::ColumnType(name));
    };
    let fixed = FixedSizeListArray::try_new(inner.clone(), *size, values, None)?;
    Ok(Arc::new(ListArray::try_new(
        outer.clone(),
        OffsetBuffer::from_lengths(lengths),
        Arc::new(fixed),
        None,
    )?))
}

/// A `List<T>` column from the per-row list lengths and the flattened values.
pub(crate) fn list(
    schema: &Schema,
    name: &'static str,
    lengths: Vec<usize>,
    values: ArrayRef,
) -> Result<ArrayRef, ContractError> {
    let DataType::List(outer) = schema_field(schema, name)?.data_type() else {
        return Err(ContractError::ColumnType(name));
    };
    Ok(Arc::new(ListArray::try_new(
        outer.clone(),
        OffsetBuffer::from_lengths(lengths),
        values,
        None,
    )?))
}

/// The observation columns with their names.
pub(crate) fn observation_columns<'a>(
    schema: &Schema,
    rows: impl Iterator<Item = &'a ObsRow> + Clone,
) -> Result<Vec<(&'static str, ArrayRef)>, ContractError> {
    let tokens = || rows.clone().flat_map(ObsRow::tokens);
    let candidates = || rows.clone().flat_map(ObsRow::candidates);
    let token_lengths: Vec<usize> = rows.clone().map(|row| row.tokens().len()).collect();
    let cand_lengths: Vec<usize> = rows.clone().map(|row| row.candidates().len()).collect();

    let cat: Int32Array = tokens().flat_map(|token| token.cat).collect();
    let num: Float32Array = tokens().flat_map(|token| token.num).collect();
    let kinds: Int32Array = candidates()
        .map(|candidate| i32::from(candidate.kind.code()))
        .collect();
    let cards: Int32Array = candidates().map(EncodedCandidate::card_code).collect();
    let parts: Int32Array = candidates().map(EncodedCandidate::part_code).collect();
    let refs: Int32Array = candidates()
        .flat_map(|candidate| candidate.refs.map(TokenIndex::code))
        .collect();
    let cand_num: Float32Array = candidates().flat_map(|candidate| candidate.num).collect();

    Ok(vec![
        (
            column::TOKENS_CAT,
            list_of_fixed(
                schema,
                column::TOKENS_CAT,
                token_lengths.clone(),
                Arc::new(cat),
            )?,
        ),
        (
            column::TOKENS_NUM,
            list_of_fixed(schema, column::TOKENS_NUM, token_lengths, Arc::new(num))?,
        ),
        (
            column::CAND_KIND,
            list(
                schema,
                column::CAND_KIND,
                cand_lengths.clone(),
                Arc::new(kinds),
            )?,
        ),
        (
            column::CAND_CARD,
            list(
                schema,
                column::CAND_CARD,
                cand_lengths.clone(),
                Arc::new(cards),
            )?,
        ),
        (
            column::CAND_PART,
            list(
                schema,
                column::CAND_PART,
                cand_lengths.clone(),
                Arc::new(parts),
            )?,
        ),
        (
            column::CAND_REF,
            list_of_fixed(
                schema,
                column::CAND_REF,
                cand_lengths.clone(),
                Arc::new(refs),
            )?,
        ),
        (
            column::CAND_NUM,
            list_of_fixed(schema, column::CAND_NUM, cand_lengths, Arc::new(cand_num))?,
        ),
    ])
}

/// The flattened values of a `List<T>` column and its row offsets.
pub(crate) fn flat_values<'a, T: ArrowPrimitiveType>(
    batch: &'a RecordBatch,
    name: &'static str,
) -> Result<(&'a [i32], &'a [T::Native]), ContractError> {
    let list = batch_column(batch, name)?
        .as_list_opt::<i32>()
        .ok_or(ContractError::ColumnType(name))?;
    let values = list
        .values()
        .as_primitive_opt::<T>()
        .ok_or(ContractError::ColumnType(name))?;
    if list.null_count() + values.null_count() > 0 {
        return Err(ContractError::ColumnType(name));
    }
    Ok((list.offsets(), values.values()))
}

/// The flattened values of a `List<FixedSizeList<T>>` column and its row
/// offsets, checked against the expected width.
fn fixed_values<'a, T: ArrowPrimitiveType>(
    batch: &'a RecordBatch,
    name: &'static str,
    width: usize,
) -> Result<(&'a [i32], &'a [T::Native]), ContractError> {
    let list = batch_column(batch, name)?
        .as_list_opt::<i32>()
        .ok_or(ContractError::ColumnType(name))?;
    let fixed = list
        .values()
        .as_fixed_size_list_opt()
        .ok_or(ContractError::ColumnType(name))?;
    let found =
        usize::try_from(fixed.value_length()).map_err(|_| ContractError::ColumnType(name))?;
    if found != width {
        return Err(ContractError::Width {
            column: name,
            expected: width,
            found,
        });
    }
    let values = fixed
        .values()
        .as_primitive_opt::<T>()
        .ok_or(ContractError::ColumnType(name))?;
    if list.null_count() + fixed.null_count() + values.null_count() > 0 {
        return Err(ContractError::ColumnType(name));
    }
    Ok((list.offsets(), values.values()))
}

pub(crate) fn span(
    offsets: &[i32],
    name: &'static str,
    row: usize,
) -> Result<(usize, usize), ContractError> {
    let bound = |position: usize| {
        offsets
            .get(position)
            .and_then(|offset| usize::try_from(*offset).ok())
            .ok_or(ContractError::ColumnType(name))
    };
    Ok((bound(row)?, bound(row + 1)?))
}

fn same_offsets(name: &'static str, left: &[i32], right: &[i32]) -> Result<(), ContractError> {
    match left
        .iter()
        .zip(right)
        .position(|(left, right)| left != right)
    {
        Some(row) => Err(ContractError::InconsistentColumn { column: name, row }),
        None if left.len() == right.len() => Ok(()),
        None => Err(ContractError::InconsistentColumn {
            column: name,
            row: left.len().min(right.len()),
        }),
    }
}

fn candidate(
    (kind, card, part): (i32, i32, i32),
    refs: &[i32],
    num: &[f32],
) -> Result<EncodedCandidate, ContractError> {
    let kind = u8::try_from(kind)
        .map_err(|_| ContractError::UnknownCode {
            vocabulary: CandKind::KEY,
            code: i64::from(kind),
        })
        .and_then(CandKind::from_code)?;
    let card = u32::try_from(card).map_err(|_| ContractError::ColumnType(column::CAND_CARD))?;
    let part = u32::try_from(part).map_err(|_| ContractError::ColumnType(column::CAND_PART))?;
    Ok(EncodedCandidate {
        kind,
        card: (card != CardId::PAD.0).then_some(CardId(card)),
        part: PartId(part),
        refs: [
            TokenIndex::from_code(refs[0])?,
            TokenIndex::from_code(refs[1])?,
        ],
        num: num.try_into().expect("the slice is CAND_NUM long"),
    })
}

/// Reads every observation row of a batch with the observation columns.
pub(crate) fn read_observations(batch: &RecordBatch) -> Result<Vec<ObsRow>, ContractError> {
    let (token_offsets, cat) = fixed_values::<Int32Type>(batch, column::TOKENS_CAT, F_CAT)?;
    let (num_offsets, num) = fixed_values::<Float32Type>(batch, column::TOKENS_NUM, F_NUM)?;
    let (cand_offsets, refs) = fixed_values::<Int32Type>(batch, column::CAND_REF, CAND_REFS)?;
    let (cand_num_offsets, cand_num) =
        fixed_values::<Float32Type>(batch, column::CAND_NUM, CAND_NUM)?;
    let (kind_offsets, kinds) = flat_values::<Int32Type>(batch, column::CAND_KIND)?;
    let (card_offsets, cards) = flat_values::<Int32Type>(batch, column::CAND_CARD)?;
    let (part_offsets, parts) = flat_values::<Int32Type>(batch, column::CAND_PART)?;
    same_offsets(column::TOKENS_NUM, token_offsets, num_offsets)?;
    same_offsets(column::CAND_NUM, cand_offsets, cand_num_offsets)?;
    same_offsets(column::CAND_KIND, cand_offsets, kind_offsets)?;
    same_offsets(column::CAND_CARD, cand_offsets, card_offsets)?;
    same_offsets(column::CAND_PART, cand_offsets, part_offsets)?;

    (0..batch.num_rows())
        .map(|row| {
            let (token_start, token_end) = span(token_offsets, column::TOKENS_CAT, row)?;
            let tokens = (token_start..token_end)
                .map(|token| Token {
                    cat: cat[token * F_CAT..(token + 1) * F_CAT]
                        .try_into()
                        .expect("the slice is F_CAT long"),
                    num: num[token * F_NUM..(token + 1) * F_NUM]
                        .try_into()
                        .expect("the slice is F_NUM long"),
                })
                .collect();
            let (cand_start, cand_end) = span(cand_offsets, column::CAND_REF, row)?;
            let candidates = (cand_start..cand_end)
                .map(|index| {
                    candidate(
                        (kinds[index], cards[index], parts[index]),
                        &refs[index * CAND_REFS..(index + 1) * CAND_REFS],
                        &cand_num[index * CAND_NUM..(index + 1) * CAND_NUM],
                    )
                })
                .collect::<Result<Vec<_>, ContractError>>()?;
            ObsRow::new(tokens, candidates)
        })
        .collect()
}
