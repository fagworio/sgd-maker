use super::super::codec::{
    LosslessEditError, append_database_record, database_collection_record_count, error, push_chunk,
    unique_chunk,
};
use crate::lcf_binary::encode_varint;

pub const MAX_ATTRIBUTE_COUNT: u32 = 5000;
pub const MAX_ATTRIBUTE_NAME_BYTES: usize = 20;
pub const MAX_ATTRIBUTE_RATE: u16 = 1000;
pub const ATTRIBUTE_DEFAULT_PROFILE: &str = "rpgmaker2003-steam-1.1.2.1-attribute-v1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDatabaseAttribute<'a> {
    pub id: u32,
    pub name: &'a [u8],
    pub attribute_type: u8,
    pub a_rate: u16,
    pub b_rate: u16,
    pub c_rate: u16,
    pub d_rate: u16,
    pub e_rate: u16,
}

pub fn database_attribute_record_count(input: &[u8]) -> Result<u32, LosslessEditError> {
    database_collection_record_count(input, "Database.attributes")
}

pub fn append_database_attribute(
    input: &[u8],
    attribute: &NewDatabaseAttribute<'_>,
) -> Result<Vec<u8>, LosslessEditError> {
    validate_new_attribute_fields(attribute)?;
    let record = encode_database_attribute(attribute);
    let prefix = format!("Database.attributes[id={}].Attribute.", attribute.id);
    let (rewritten, after) = append_database_record(
        input,
        "Database.attributes",
        &prefix,
        "attribute",
        attribute.id,
        &record,
    )?;
    let name_path = format!("{prefix}name");
    if unique_chunk(&after, &name_path)?.size != attribute.name.len() {
        return Err(error(
            "attribute_creation_postcondition_failed",
            "Re-auditing RPG_RT.ldb did not confirm the appended Attribute name.",
        ));
    }
    Ok(rewritten)
}

fn validate_new_attribute_fields(
    attribute: &NewDatabaseAttribute<'_>,
) -> Result<(), LosslessEditError> {
    if attribute.id == 0 || attribute.id > MAX_ATTRIBUTE_COUNT {
        return Err(error(
            "attribute_id_out_of_range",
            "new_attribute_id must be within 1..=5000.",
        ));
    }
    if attribute.name.is_empty()
        || attribute.name.len() > MAX_ATTRIBUTE_NAME_BYTES
        || attribute.name.iter().all(|b| b.is_ascii_whitespace())
        || attribute.name.iter().any(|&b| b < 0x20 || b == 0x7f)
    {
        return Err(error(
            "attribute_name_invalid",
            "Attribute name must be non-empty and 1..=20 bytes without control chars.",
        ));
    }
    if attribute.attribute_type > 1 {
        return Err(error(
            "attribute_type_invalid",
            "attribute_type must be 0 (physical) or 1 (magical).",
        ));
    }
    if [
        attribute.a_rate,
        attribute.b_rate,
        attribute.c_rate,
        attribute.d_rate,
        attribute.e_rate,
    ]
    .iter()
    .any(|&rate| rate > MAX_ATTRIBUTE_RATE)
    {
        return Err(error(
            "attribute_rate_out_of_range",
            "Attribute rates a_rate..e_rate must be within 0..=1000.",
        ));
    }
    Ok(())
}

fn encode_database_attribute(attribute: &NewDatabaseAttribute<'_>) -> Vec<u8> {
    let mut record = Vec::new();
    push_chunk(&mut record, 0x01, attribute.name);
    push_chunk(
        &mut record,
        0x02,
        &encode_varint(u32::from(attribute.attribute_type)),
    );
    if attribute.a_rate != 300 {
        push_chunk(
            &mut record,
            0x0b,
            &encode_varint(u32::from(attribute.a_rate)),
        );
    }
    if attribute.b_rate != 200 {
        push_chunk(
            &mut record,
            0x0c,
            &encode_varint(u32::from(attribute.b_rate)),
        );
    }
    if attribute.c_rate != 100 {
        push_chunk(
            &mut record,
            0x0d,
            &encode_varint(u32::from(attribute.c_rate)),
        );
    }
    if attribute.d_rate != 50 {
        push_chunk(
            &mut record,
            0x0e,
            &encode_varint(u32::from(attribute.d_rate)),
        );
    }
    if attribute.e_rate != 0 {
        push_chunk(
            &mut record,
            0x0f,
            &encode_varint(u32::from(attribute.e_rate)),
        );
    }
    record.extend(encode_varint(0));
    record
}
