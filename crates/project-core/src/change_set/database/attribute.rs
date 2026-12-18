use super::super::{ChangeSetError, error};
use super::item::encode_item_text_bytes;
use crate::ProposalContextIndex;
use crate::lcf_lossless::{
    ATTRIBUTE_DEFAULT_PROFILE, MAX_ATTRIBUTE_COUNT, MAX_ATTRIBUTE_NAME_BYTES, MAX_ATTRIBUTE_RATE,
    NewDatabaseAttribute,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

fn default_a_rate() -> u16 {
    300
}
fn default_b_rate() -> u16 {
    200
}
fn default_c_rate() -> u16 {
    100
}
fn default_d_rate() -> u16 {
    50
}
fn default_e_rate() -> u16 {
    0
}

fn deserialize_attribute_type<'de, D>(deserializer: D) -> Result<u8, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = Value::deserialize(deserializer)?;
    if let Some(n) = val.as_u64() {
        return u8::try_from(n).map_err(serde::de::Error::custom);
    }
    match val.as_str() {
        Some("physical") => Ok(0),
        Some("magical") => Ok(1),
        _ => Err(serde::de::Error::custom(
            "attribute_type must be 'physical'/'magical' or 0/1",
        )),
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CreateAttributeOperation {
    pub new_attribute_id: u32,
    pub name: String,
    pub encoding: String,
    #[serde(deserialize_with = "deserialize_attribute_type")]
    pub attribute_type: u8,
    #[serde(default = "default_a_rate")]
    pub a_rate: u16,
    #[serde(default = "default_b_rate")]
    pub b_rate: u16,
    #[serde(default = "default_c_rate")]
    pub c_rate: u16,
    #[serde(default = "default_d_rate")]
    pub d_rate: u16,
    #[serde(default = "default_e_rate")]
    pub e_rate: u16,
}

pub fn parse_create_attribute_operation(
    val: &Value,
) -> Result<CreateAttributeOperation, ChangeSetError> {
    let mut obj = val
        .as_object()
        .ok_or_else(|| error("operation_invalid", "Expected attribute creation object."))?
        .clone();
    obj.remove("operation");
    obj.remove("default_profile");
    obj.remove("existing_attribute_count");
    obj.remove("preservation_verified");
    if let Some(attr_type) = obj.get("attribute_type").and_then(Value::as_str) {
        let code = match attr_type {
            "physical" => 0,
            "magical" => 1,
            _ => {
                return Err(error(
                    "operation_invalid",
                    "attribute_type must be 'physical' or 'magical' (or 0/1).",
                ));
            }
        };
        obj.insert("attribute_type".to_owned(), json!(code));
    }
    serde_json::from_value(Value::Object(obj)).map_err(|_| {
        error(
            "operation_invalid",
            "The attribute creation operation is malformed or outside its typed contract.",
        )
    })
}

pub fn build_new_database_attribute<'a>(
    op: &CreateAttributeOperation,
    name_bytes: &'a [u8],
) -> NewDatabaseAttribute<'a> {
    NewDatabaseAttribute {
        id: op.new_attribute_id,
        name: name_bytes,
        attribute_type: op.attribute_type,
        a_rate: op.a_rate,
        b_rate: op.b_rate,
        c_rate: op.c_rate,
        d_rate: op.d_rate,
        e_rate: op.e_rate,
    }
}

pub(crate) fn validate_attribute_creation_linkage(
    proposal: &Value,
    op: &CreateAttributeOperation,
) -> Result<(), ChangeSetError> {
    if proposal.get("kind").and_then(Value::as_str) != Some("attribute")
        || proposal.pointer("/proposal/action").and_then(Value::as_str) != Some("create")
    {
        return Err(error(
            "proposal_operation_mismatch",
            "The proposal must have kind 'attribute' and action 'create' for database.attribute.create.",
        ));
    }
    let Some(creation) = proposal.pointer("/proposal/creation") else {
        return Err(error(
            "proposal_operation_mismatch",
            "The attribute proposal must contain a typed creation object.",
        ));
    };
    let type_matches = match creation.get("attribute_type") {
        Some(v) if v.as_u64() == Some(u64::from(op.attribute_type)) => true,
        Some(v) if v.as_str() == Some("physical") => op.attribute_type == 0,
        Some(v) if v.as_str() == Some("magical") => op.attribute_type == 1,
        _ => false,
    };
    let linked = creation.get("new_attribute_id").and_then(Value::as_u64)
        == Some(u64::from(op.new_attribute_id))
        && creation.get("name").and_then(Value::as_str) == Some(op.name.as_str())
        && creation.get("encoding").and_then(Value::as_str) == Some(op.encoding.as_str())
        && type_matches
        && creation
            .get("default_profile")
            .and_then(Value::as_str)
            .is_none_or(|p| p == ATTRIBUTE_DEFAULT_PROFILE);
    if !linked {
        return Err(error(
            "proposal_operation_mismatch",
            "The ChangeSet operation does not match the approved Attribute creation proposal.",
        ));
    }
    Ok(())
}

pub fn validate_attribute_creation(
    context: &ProposalContextIndex,
    proposal: &Value,
    effective_encoding: Option<&str>,
    effective_encoding_source: &str,
) -> Vec<Value> {
    let mut errors = Vec::new();
    let Some(creation) = proposal.pointer("/proposal/creation") else {
        errors.push(json!({
            "code": "attribute_creation_missing",
            "field": "proposal.creation",
            "message": "A criação de atributo exige o objeto proposal.creation.",
        }));
        return errors;
    };

    let attr_ids = context.database_record_ids.get("attributes");
    let existing_count = attr_ids.map_or(0, |s| s.len() as u32);
    let next_expected = existing_count.saturating_add(1);
    match creation.get("new_attribute_id").and_then(Value::as_u64) {
        Some(id) if id == 0 || id > u64::from(MAX_ATTRIBUTE_COUNT) => {
            errors.push(json!({
                "code": "attribute_id_out_of_range",
                "field": "creation.new_attribute_id",
                "message": "new_attribute_id deve estar entre 1 e 5000.",
            }));
        }
        Some(id) if attr_ids.is_some_and(|s| s.contains(&(id as u32))) => {
            errors.push(json!({
                "code": "attribute_id_collision",
                "field": "creation.new_attribute_id",
                "id": id,
                "message": "Já existe um atributo com esse ID.",
            }));
        }
        Some(id) if id as u32 != next_expected => {
            errors.push(json!({
                "code": "attribute_id_not_sequential",
                "field": "creation.new_attribute_id",
                "expected": next_expected,
                "actual": id,
                "message": format!("new_attribute_id deve ser o próximo ID sequencial ({next_expected})."),
            }));
        }
        Some(_) => {}
        None => {
            errors.push(json!({
                "code": "attribute_id_missing",
                "field": "creation.new_attribute_id",
                "message": "new_attribute_id é obrigatório.",
            }));
        }
    }

    let encoding_req = creation
        .get("encoding")
        .and_then(Value::as_str)
        .unwrap_or("ascii");
    match creation.get("name").and_then(Value::as_str) {
        Some(name) if !name.trim().is_empty() => {
            match encode_item_text_bytes(
                name,
                encoding_req,
                effective_encoding,
                effective_encoding_source,
            ) {
                Ok(bytes) if bytes.len() > MAX_ATTRIBUTE_NAME_BYTES => {
                    errors.push(json!({
                        "code": "attribute_name_too_long",
                        "field": "creation.name",
                        "max_bytes": MAX_ATTRIBUTE_NAME_BYTES,
                        "message": "O nome do atributo excede 20 bytes.",
                    }));
                }
                Err(err) => {
                    errors.push(json!({
                        "code": err.code,
                        "field": "creation.name",
                        "message": err.message,
                    }));
                }
                Ok(_) => {}
            }
        }
        _ => {
            errors.push(json!({
                "code": "attribute_name_missing",
                "field": "creation.name",
                "message": "O nome do atributo é obrigatório e não pode ser vazio.",
            }));
        }
    }

    let type_ok = match creation.get("attribute_type") {
        Some(v) if v.as_u64().is_some_and(|n| n <= 1) => true,
        Some(v) if matches!(v.as_str(), Some("physical" | "magical")) => true,
        _ => false,
    };
    if !type_ok {
        errors.push(json!({
            "code": "attribute_type_invalid",
            "field": "creation.attribute_type",
            "message": "attribute_type deve ser 'physical' (0) ou 'magical' (1).",
        }));
    }

    for rate_field in ["a_rate", "b_rate", "c_rate", "d_rate", "e_rate"] {
        if let Some(val) = creation.get(rate_field)
            && val
                .as_u64()
                .is_none_or(|n| n > u64::from(MAX_ATTRIBUTE_RATE))
        {
            errors.push(json!({
                "code": "attribute_rate_out_of_range",
                "field": format!("creation.{rate_field}"),
                "message": format!("{rate_field} deve estar entre 0 e {MAX_ATTRIBUTE_RATE}."),
            }));
        }
    }

    if let Some(profile) = creation.get("default_profile").and_then(Value::as_str)
        && profile != ATTRIBUTE_DEFAULT_PROFILE
    {
        errors.push(json!({
            "code": "attribute_default_profile_invalid",
            "field": "creation.default_profile",
            "message": format!("default_profile deve ser '{ATTRIBUTE_DEFAULT_PROFILE}'."),
        }));
    }

    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    fn sample_context() -> ProposalContextIndex {
        let mut db = BTreeMap::new();
        db.insert("attributes".to_owned(), BTreeSet::from([1, 2]));
        ProposalContextIndex {
            status: "ok".to_owned(),
            diagnostics: Vec::new(),
            maps: BTreeMap::new(),
            switch_ids: BTreeSet::new(),
            variable_ids: BTreeSet::new(),
            actor_ids: BTreeSet::new(),
            database_record_ids: db,
            equipment_types: BTreeMap::new(),
            equipment_permissions: BTreeMap::new(),
            events: Vec::new(),
            asset_values: BTreeSet::new(),
            lcf_files: BTreeSet::new(),
        }
    }

    #[test]
    fn validate_attribute_creation_accepts_physical_and_magical() {
        let ctx = sample_context();
        let phys = json!({
            "kind": "attribute",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_attribute_id": 3,
                    "name": "Slash",
                    "encoding": "ascii",
                    "attribute_type": "physical",
                    "a_rate": 200,
                    "b_rate": 150,
                    "c_rate": 120,
                    "d_rate": 75,
                    "e_rate": 50,
                    "default_profile": ATTRIBUTE_DEFAULT_PROFILE
                }
            }
        });
        assert!(validate_attribute_creation(&ctx, &phys, None, "none").is_empty());

        let mag = json!({
            "kind": "attribute",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_attribute_id": 3,
                    "name": "Plasma",
                    "encoding": "ascii",
                    "attribute_type": "magical",
                    "a_rate": 250,
                    "b_rate": 175,
                    "c_rate": 150,
                    "d_rate": 50,
                    "e_rate": 0,
                    "default_profile": ATTRIBUTE_DEFAULT_PROFILE
                }
            }
        });
        assert!(validate_attribute_creation(&ctx, &mag, None, "none").is_empty());
    }

    #[test]
    fn validate_attribute_creation_collects_multiple_errors_and_boundaries() {
        let ctx = sample_context();
        let bad = json!({
            "kind": "attribute",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_attribute_id": 2,
                    "name": "TooLongAttributeName21",
                    "encoding": "ascii",
                    "attribute_type": "cosmic",
                    "a_rate": 1001,
                    "e_rate": -1,
                    "default_profile": "wrong"
                }
            }
        });
        let errs = validate_attribute_creation(&ctx, &bad, None, "none");
        let codes: BTreeSet<&str> = errs
            .iter()
            .filter_map(|e| e.get("code").and_then(Value::as_str))
            .collect();
        assert!(codes.contains("attribute_id_collision"));
        assert!(codes.contains("attribute_name_too_long"));
        assert!(codes.contains("attribute_type_invalid"));
        assert!(codes.contains("attribute_rate_out_of_range"));
        assert!(codes.contains("attribute_default_profile_invalid"));
    }
}
