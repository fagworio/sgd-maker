use super::super::codec::{
    LosslessEditError, append_database_record, database_collection_record_count, error, push_chunk,
    unique_chunk,
};
use crate::lcf_binary::encode_varint;

pub const MAX_ITEM_COUNT: u32 = 5_000;
pub const MAX_ITEM_NAME_BYTES: usize = 20;
pub const MAX_ITEM_DESCRIPTION_BYTES: usize = 50;
pub const MAX_ITEM_PRICE: u32 = 999_999;
pub const MAX_ITEM_USES: u8 = 5;
pub const MAX_ITEM_RECOVER_HP: u16 = 999;
pub const MAX_ITEM_RECOVER_HP_RATE: u8 = 100;
pub const MAX_ITEM_RECOVER_SP: u16 = 999;
pub const MAX_ITEM_RECOVER_SP_RATE: u8 = 100;

/// Type-specific payload for creating a new RPG Maker 2003 `Item` record (`R10.08-A`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewDatabaseItemKind<'a> {
    Common,
    Medicine {
        uses: u8,
        entire_party: bool,
        recover_hp_rate: u8,
        recover_hp: u16,
        recover_sp_rate: u8,
        recover_sp: u16,
        occasion_field_only: bool,
        ko_only: bool,
        cured_state_ids: &'a [u32],
        usable_actor_ids: Option<&'a [u32]>,
        usable_class_ids: Option<&'a [u32]>,
    },
}

/// A new database item built from explicit typed fields in RPG Maker 2003.
///
/// The builder preserves all existing item records byte-for-byte and writes
/// only the new item record to `Database.items`. It is buffer-only; it does
/// not modify an LDB on disk or authorize a transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDatabaseItem<'a> {
    pub id: u32,
    pub name: &'a [u8],
    pub description: &'a [u8],
    pub price: u32,
    pub kind: NewDatabaseItemKind<'a>,
}

/// Returns the number of existing records in `Database.items`.
pub fn database_item_record_count(input: &[u8]) -> Result<u32, LosslessEditError> {
    database_collection_record_count(input, "Database.items")
}

/// Appends a fresh database item (`Common` or `Medicine`) using explicit typed fields.
///
/// The operation requires the next sequential item ID and preserves all
/// existing item records byte-for-byte. The output is an in-memory LDB buffer;
/// it is not connected to ChangeSet or any filesystem writer.
pub fn append_database_item(
    input: &[u8],
    item: &NewDatabaseItem<'_>,
) -> Result<Vec<u8>, LosslessEditError> {
    validate_new_item_fields(item)?;
    let item_record = encode_database_item(item);
    let new_item_prefix = format!("Database.items[id={}].Item.", item.id);
    let (rewritten, after) = append_database_record(
        input,
        "Database.items",
        &new_item_prefix,
        "item",
        item.id,
        &item_record,
    )?;
    let name_path = format!("{new_item_prefix}name");
    let name_chunk = unique_chunk(&after, &name_path)?;
    let name_end = name_chunk
        .payload_offset
        .checked_add(name_chunk.size)
        .ok_or_else(|| error("lcf_range_invalid", "The item name range overflowed."))?;
    if rewritten.get(name_chunk.payload_offset..name_end) != Some(item.name) {
        return Err(error(
            "rewrite_readback_failed",
            "The new item name did not match the requested encoded bytes.",
        ));
    }
    Ok(rewritten)
}

fn validate_item_text_bytes(
    bytes: &[u8],
    maximum_bytes: usize,
    allow_empty: bool,
    code: &'static str,
) -> Result<(), LosslessEditError> {
    let is_blank = bytes.iter().all(|b| b.is_ascii_whitespace());
    if (!allow_empty && (bytes.is_empty() || is_blank))
        || bytes.iter().any(|b| *b < 0x20 || *b == 0x7f)
        || bytes.len() > maximum_bytes
    {
        return Err(error(
            code,
            "Item text fields must contain printable single-byte text within RPG Maker 2003 limits.",
        ));
    }
    Ok(())
}

fn validate_id_list(ids: &[u32], code: &'static str) -> Result<(), LosslessEditError> {
    if ids.iter().any(|id| *id == 0 || *id > MAX_ITEM_COUNT) {
        return Err(error(code, "Item reference IDs must be within 1..=5000."));
    }
    Ok(())
}

fn validate_new_item_fields(item: &NewDatabaseItem<'_>) -> Result<(), LosslessEditError> {
    if item.id == 0 || item.id > MAX_ITEM_COUNT {
        return Err(error(
            "item_id_invalid",
            "An RPG Maker item ID must be within 1..=5000.",
        ));
    }
    validate_item_text_bytes(item.name, MAX_ITEM_NAME_BYTES, false, "item_name_invalid")?;
    validate_item_text_bytes(
        item.description,
        MAX_ITEM_DESCRIPTION_BYTES,
        true,
        "item_description_invalid",
    )?;
    if item.price > MAX_ITEM_PRICE {
        return Err(error(
            "item_price_out_of_range",
            "An item price must be within 0..=999999.",
        ));
    }
    match &item.kind {
        NewDatabaseItemKind::Common => {}
        NewDatabaseItemKind::Medicine {
            uses,
            recover_hp_rate,
            recover_hp,
            recover_sp_rate,
            recover_sp,
            cured_state_ids,
            usable_actor_ids,
            usable_class_ids,
            ..
        } => {
            if *uses > MAX_ITEM_USES {
                return Err(error(
                    "item_uses_out_of_range",
                    "Medicine uses must be within 0..=5 (0 = unlimited).",
                ));
            }
            if *recover_hp_rate > MAX_ITEM_RECOVER_HP_RATE {
                return Err(error(
                    "item_recover_hp_rate_out_of_range",
                    "Medicine recover_hp_rate must be within 0..=100.",
                ));
            }
            if *recover_hp > MAX_ITEM_RECOVER_HP {
                return Err(error(
                    "item_recover_hp_out_of_range",
                    "Medicine recover_hp must be within 0..=999.",
                ));
            }
            if *recover_sp_rate > MAX_ITEM_RECOVER_SP_RATE {
                return Err(error(
                    "item_recover_sp_rate_out_of_range",
                    "Medicine recover_sp_rate must be within 0..=100.",
                ));
            }
            if *recover_sp > MAX_ITEM_RECOVER_SP {
                return Err(error(
                    "item_recover_sp_out_of_range",
                    "Medicine recover_sp must be within 0..=999.",
                ));
            }
            let has_effect = *recover_hp > 0
                || *recover_hp_rate > 0
                || *recover_sp > 0
                || *recover_sp_rate > 0
                || !cured_state_ids.is_empty();
            if !has_effect {
                return Err(error(
                    "medicine_effect_missing",
                    "A Medicine item must have at least one active effect (HP, SP, or cured state).",
                ));
            }
            validate_id_list(cured_state_ids, "item_state_id_invalid")?;
            if let Some(actors) = usable_actor_ids {
                validate_id_list(actors, "item_actor_id_invalid")?;
            }
            if let Some(classes) = usable_class_ids {
                validate_id_list(classes, "item_class_id_invalid")?;
            }
        }
    }
    Ok(())
}

fn push_bool_bitset(
    record: &mut Vec<u8>,
    size_chunk_id: u32,
    data_chunk_id: u32,
    ids: Option<&[u32]>,
) {
    let Some(ids) = ids.filter(|slice| !slice.is_empty()) else {
        push_chunk(record, data_chunk_id, &[]);
        return;
    };
    let max_id = ids.iter().copied().max().unwrap_or(0) as usize;
    let mut bytes = vec![0u8; max_id];
    for &id in ids {
        if let Some(slot) = id
            .checked_sub(1)
            .and_then(|idx| bytes.get_mut(idx as usize))
        {
            *slot = 1;
        }
    }
    push_chunk(record, size_chunk_id, &encode_varint(max_id as u32));
    push_chunk(record, data_chunk_id, &bytes);
}

fn encode_database_item(item: &NewDatabaseItem<'_>) -> Vec<u8> {
    let mut record = Vec::new();
    push_chunk(&mut record, 0x01, item.name);
    if !item.description.is_empty() {
        push_chunk(&mut record, 0x02, item.description);
    }
    let item_type = match item.kind {
        NewDatabaseItemKind::Common => 0u32,
        NewDatabaseItemKind::Medicine { .. } => 6u32,
    };
    push_chunk(&mut record, 0x03, &encode_varint(item_type));
    if item.price > 0 {
        push_chunk(&mut record, 0x05, &encode_varint(item.price));
    }
    match &item.kind {
        NewDatabaseItemKind::Common => {
            push_chunk(&mut record, 0x0f, &[0x00]); // two_handed
            push_chunk(&mut record, 0x1f, &[0x00]); // entire_party
            push_chunk(&mut record, 0x33, &[0x00]); // using_message
            push_bool_bitset(&mut record, 0x3d, 0x3e, None); // actor_set
            push_bool_bitset(&mut record, 0x3f, 0x40, None); // state_set
            push_bool_bitset(&mut record, 0x41, 0x42, None); // attribute_set
            push_chunk(&mut record, 0x46, &[0x01, 0x01, 0x00]); // animation_data
            push_bool_bitset(&mut record, 0x48, 0x49, None); // class_set
        }
        NewDatabaseItemKind::Medicine {
            uses,
            entire_party,
            recover_hp_rate,
            recover_hp,
            recover_sp_rate,
            recover_sp,
            occasion_field_only,
            ko_only,
            cured_state_ids,
            usable_actor_ids,
            usable_class_ids,
        } => {
            if *uses != 1 {
                push_chunk(&mut record, 0x06, &encode_varint(u32::from(*uses)));
            }
            push_chunk(&mut record, 0x0f, &[0x00]); // two_handed
            push_chunk(&mut record, 0x1f, &[u8::from(*entire_party)]);
            if *recover_hp_rate > 0 {
                push_chunk(
                    &mut record,
                    0x20,
                    &encode_varint(u32::from(*recover_hp_rate)),
                );
            }
            if *recover_hp > 0 {
                push_chunk(&mut record, 0x21, &encode_varint(u32::from(*recover_hp)));
            }
            if *recover_sp_rate > 0 {
                push_chunk(
                    &mut record,
                    0x22,
                    &encode_varint(u32::from(*recover_sp_rate)),
                );
            }
            if *recover_sp > 0 {
                push_chunk(&mut record, 0x23, &encode_varint(u32::from(*recover_sp)));
            }
            if *occasion_field_only {
                push_chunk(&mut record, 0x25, &[0x01]);
            }
            if *ko_only {
                push_chunk(&mut record, 0x26, &[0x01]);
            }
            push_chunk(&mut record, 0x33, &[0x00]); // using_message
            push_bool_bitset(&mut record, 0x3d, 0x3e, *usable_actor_ids);
            push_bool_bitset(&mut record, 0x3f, 0x40, Some(cured_state_ids));
            push_bool_bitset(&mut record, 0x41, 0x42, None); // attribute_set
            push_chunk(&mut record, 0x46, &[0x01, 0x01, 0x00]); // animation_data
            push_bool_bitset(&mut record, 0x48, 0x49, *usable_class_ids);
        }
    }
    record.push(0x00);
    record
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lcf_audit;

    fn chunk(id: u32, payload: &[u8]) -> Vec<u8> {
        let mut result = encode_varint(id);
        result.extend(encode_varint(payload.len() as u32));
        result.extend_from_slice(payload);
        result
    }

    fn minimal_ldb_with_one_item() -> Vec<u8> {
        let mut item1 = Vec::new();
        item1.extend(chunk(0x01, b"Potion"));
        item1.extend(chunk(0x03, &[0x06]));
        item1.extend(chunk(0x05, &[0x28]));
        item1.extend(chunk(0x21, &[0x32]));
        item1.push(0x00);

        let mut items_array = encode_varint(1);
        items_array.extend(encode_varint(1));
        items_array.extend_from_slice(&item1);

        let mut ldb = encode_varint("LcfDataBase".len() as u32);
        ldb.extend_from_slice(b"LcfDataBase");
        ldb.extend(chunk(0x0d, &items_array));
        ldb.push(0x00);
        ldb
    }

    #[test]
    fn append_common_and_medicine_items_preserves_existing_records_and_audits_cleanly() {
        let base = minimal_ldb_with_one_item();
        assert_eq!(database_item_record_count(&base).unwrap(), 1);

        let with_common = append_database_item(
            &base,
            &NewDatabaseItem {
                id: 2,
                name: b"Rusty Gate Key",
                description: b"Opens the old gate",
                price: 0,
                kind: NewDatabaseItemKind::Common,
            },
        )
        .unwrap();
        assert_eq!(database_item_record_count(&with_common).unwrap(), 2);
        assert_eq!(lcf_audit::audit_bytes(&with_common).status, "ok");

        let with_medicine = append_database_item(
            &with_common,
            &NewDatabaseItem {
                id: 3,
                name: b"Sunleaf Tonic",
                description: b"Restores 80 HP and cures Poison",
                price: 120,
                kind: NewDatabaseItemKind::Medicine {
                    uses: 1,
                    entire_party: false,
                    recover_hp_rate: 0,
                    recover_hp: 80,
                    recover_sp_rate: 0,
                    recover_sp: 0,
                    occasion_field_only: true,
                    ko_only: false,
                    cured_state_ids: &[2],
                    usable_actor_ids: None,
                    usable_class_ids: None,
                },
            },
        )
        .unwrap();
        assert_eq!(database_item_record_count(&with_medicine).unwrap(), 3);
        let audit = lcf_audit::audit_bytes(&with_medicine);
        assert_eq!(audit.status, "ok");
        assert!(
            audit
                .chunks
                .iter()
                .any(|c| c.logical_path == "Database.items[id=3].Item.state_set" && c.size == 2)
        );
    }

    #[test]
    fn append_item_rejects_invalid_limits_and_missing_medicine_effect() {
        let base = minimal_ldb_with_one_item();
        let wrong_id = append_database_item(
            &base,
            &NewDatabaseItem {
                id: 3,
                name: b"Key",
                description: b"",
                price: 0,
                kind: NewDatabaseItemKind::Common,
            },
        )
        .unwrap_err();
        assert_eq!(wrong_id.code, "item_id_not_next");

        let high_price = append_database_item(
            &base,
            &NewDatabaseItem {
                id: 2,
                name: b"Gold",
                description: b"",
                price: 1_000_000,
                kind: NewDatabaseItemKind::Common,
            },
        )
        .unwrap_err();
        assert_eq!(high_price.code, "item_price_out_of_range");

        let empty_med = append_database_item(
            &base,
            &NewDatabaseItem {
                id: 2,
                name: b"Placebo",
                description: b"",
                price: 10,
                kind: NewDatabaseItemKind::Medicine {
                    uses: 1,
                    entire_party: false,
                    recover_hp_rate: 0,
                    recover_hp: 0,
                    recover_sp_rate: 0,
                    recover_sp: 0,
                    occasion_field_only: false,
                    ko_only: false,
                    cured_state_ids: &[],
                    usable_actor_ids: None,
                    usable_class_ids: None,
                },
            },
        )
        .unwrap_err();
        assert_eq!(empty_med.code, "medicine_effect_missing");
    }
}
