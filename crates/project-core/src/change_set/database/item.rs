use super::super::ChangeSetError;
use super::super::preview::{error, validate_project_encoding_with_source};
use crate::ProposalContextIndex;
use crate::lcf_lossless::{
    MAX_ITEM_COUNT, MAX_ITEM_DESCRIPTION_BYTES, MAX_ITEM_NAME_BYTES, MAX_ITEM_PRICE,
    MAX_ITEM_RECOVER_HP, MAX_ITEM_RECOVER_HP_RATE, MAX_ITEM_RECOVER_SP, MAX_ITEM_RECOVER_SP_RATE,
    MAX_ITEM_USES, NewDatabaseItem, NewDatabaseItemKind,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub const ITEM_DEFAULT_PROFILE: &str = "rpgmaker2003-steam-1.1.2.1-item-v1";

fn default_item_uses() -> u8 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "item_type", rename_all = "snake_case")]
pub enum ItemKindPayload {
    Common,
    Medicine {
        #[serde(default = "default_item_uses")]
        uses: u8,
        #[serde(default)]
        entire_party: bool,
        #[serde(default)]
        recover_hp_rate: u8,
        #[serde(default)]
        recover_hp: u16,
        #[serde(default)]
        recover_sp_rate: u8,
        #[serde(default)]
        recover_sp: u16,
        #[serde(default)]
        occasion_field: bool,
        #[serde(default)]
        ko_only: bool,
        #[serde(default)]
        cured_state_ids: Vec<u32>,
        #[serde(default)]
        usable_actor_ids: Option<Vec<u32>>,
        #[serde(default)]
        usable_class_ids: Option<Vec<u32>>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateItemOperation {
    pub new_item_id: u32,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub price: u32,
    pub encoding: String,
    #[serde(flatten)]
    pub kind: ItemKindPayload,
}

impl ItemKindPayload {
    pub fn item_type_str(&self) -> &'static str {
        match self {
            Self::Common => "common",
            Self::Medicine { .. } => "medicine",
        }
    }
}

pub fn encode_item_text_bytes(
    text: &str,
    requested_encoding: &str,
    effective_encoding: Option<&str>,
    effective_encoding_source: &str,
) -> Result<Vec<u8>, ChangeSetError> {
    if !matches!(requested_encoding, "ascii" | "windows-1252") {
        return Err(error(
            "item_creation_encoding_unsupported",
            "Item creation supports 'ascii' or 'windows-1252' (with verified editor/runtime evidence).",
        ));
    }
    if requested_encoding == "ascii" {
        if !text.is_ascii() || text.bytes().any(|b| b.is_ascii_control()) {
            return Err(error(
                "item_text_encoding_invalid",
                "Item text must be printable ASCII when encoding is 'ascii'.",
            ));
        }
        return Ok(text.as_bytes().to_vec());
    }
    validate_project_encoding_with_source(
        text,
        requested_encoding,
        effective_encoding,
        effective_encoding_source,
    )?;
    let (encoded, _, had_unmappable) = encoding_rs::WINDOWS_1252.encode(text);
    if had_unmappable || encoded.iter().any(|b| *b < 0x20 || *b == 0x7f) {
        return Err(error(
            "item_text_encoding_invalid",
            "Item text contains characters not representable in printable Windows-1252.",
        ));
    }
    Ok(encoded.into_owned())
}

pub fn build_new_database_item<'a>(
    op: &'a CreateItemOperation,
    name_bytes: &'a [u8],
    description_bytes: &'a [u8],
) -> NewDatabaseItem<'a> {
    let kind = match &op.kind {
        ItemKindPayload::Common => NewDatabaseItemKind::Common,
        ItemKindPayload::Medicine {
            uses,
            entire_party,
            recover_hp_rate,
            recover_hp,
            recover_sp_rate,
            recover_sp,
            occasion_field,
            ko_only,
            cured_state_ids,
            usable_actor_ids,
            usable_class_ids,
        } => NewDatabaseItemKind::Medicine {
            uses: *uses,
            entire_party: *entire_party,
            recover_hp_rate: *recover_hp_rate,
            recover_hp: *recover_hp,
            recover_sp_rate: *recover_sp_rate,
            recover_sp: *recover_sp,
            occasion_field_only: *occasion_field,
            ko_only: *ko_only,
            cured_state_ids: cured_state_ids.as_slice(),
            usable_actor_ids: usable_actor_ids.as_deref(),
            usable_class_ids: usable_class_ids.as_deref(),
        },
    };
    NewDatabaseItem {
        id: op.new_item_id,
        name: name_bytes,
        description: description_bytes,
        price: op.price,
        kind,
    }
}

/// Parses a `database.item.create` JSON operation object (e.g. from staged `manifest.json`).
pub fn parse_item_create_operation_value(
    operation: &Value,
) -> Result<CreateItemOperation, ChangeSetError> {
    let Some(obj) = operation.as_object() else {
        return Err(error(
            "operation_invalid",
            "The item creation operation must be a JSON object.",
        ));
    };
    if obj.get("operation").and_then(Value::as_str) != Some("database.item.create") {
        return Err(error(
            "operation_unsupported",
            "Expected a database.item.create operation.",
        ));
    }
    let mut cleaned = serde_json::Map::new();
    for (k, v) in obj {
        if matches!(
            k.as_str(),
            "operation" | "existing_item_count" | "preservation_verified" | "default_profile"
        ) {
            continue;
        }
        cleaned.insert(k.clone(), v.clone());
    }
    serde_json::from_value::<CreateItemOperation>(Value::Object(cleaned))
        .map_err(|_| error("operation_invalid", "Invalid database.item.create payload."))
}

pub(crate) fn validate_item_creation_linkage(
    proposal: &Value,
    op: &CreateItemOperation,
) -> Result<(), ChangeSetError> {
    if proposal.get("kind").and_then(Value::as_str) != Some("item")
        || proposal.pointer("/proposal/action").and_then(Value::as_str) != Some("create")
    {
        return Err(error(
            "proposal_operation_mismatch",
            "The proposal must have kind 'item' and action 'create' for database.item.create.",
        ));
    }
    let Some(creation) = proposal.pointer("/proposal/creation") else {
        return Err(error(
            "proposal_operation_mismatch",
            "The item proposal must contain a typed creation object.",
        ));
    };

    let mut expected_refs = BTreeSet::new();
    if let ItemKindPayload::Medicine {
        cured_state_ids,
        usable_actor_ids,
        usable_class_ids,
        ..
    } = &op.kind
    {
        for id in cured_state_ids {
            expected_refs.insert(("states", *id));
        }
        if let Some(actors) = usable_actor_ids {
            for id in actors {
                expected_refs.insert(("actors", *id));
            }
        }
        if let Some(classes) = usable_class_ids {
            for id in classes {
                expected_refs.insert(("classes", *id));
            }
        }
    }

    let proposal_refs_array = proposal
        .pointer("/proposal/database_references")
        .and_then(Value::as_array);
    let refs_match = match proposal_refs_array {
        None => expected_refs.is_empty(),
        Some(items) => {
            let parsed = items
                .iter()
                .filter_map(|item| {
                    let cat = item.get("category").and_then(Value::as_str)?;
                    let id = item
                        .get("id")
                        .and_then(Value::as_u64)
                        .and_then(|v| u32::try_from(v).ok())?;
                    Some((cat, id))
                })
                .collect::<BTreeSet<_>>();
            parsed == expected_refs && items.len() == expected_refs.len()
        }
    };

    let creation_matches = creation.get("new_item_id").and_then(Value::as_u64)
        == Some(u64::from(op.new_item_id))
        && creation.get("item_type").and_then(Value::as_str) == Some(op.kind.item_type_str())
        && creation.get("name").and_then(Value::as_str) == Some(op.name.as_str())
        && creation
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("")
            == op.description.as_str()
        && creation.get("price").and_then(Value::as_u64).unwrap_or(0) == u64::from(op.price)
        && creation.get("default_profile").and_then(Value::as_str) == Some(ITEM_DEFAULT_PROFILE);

    let kind_matches = match &op.kind {
        ItemKindPayload::Common => true,
        ItemKindPayload::Medicine {
            uses,
            entire_party,
            recover_hp_rate,
            recover_hp,
            recover_sp_rate,
            recover_sp,
            occasion_field,
            ko_only,
            cured_state_ids,
            usable_actor_ids,
            usable_class_ids,
        } => {
            let u32_vec_matches = |field: &str, expected: &[u32]| {
                creation
                    .get(field)
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()))
                            .collect::<Vec<_>>()
                            == expected
                    })
                    .unwrap_or(expected.is_empty())
            };
            let opt_u32_vec_matches = |field: &str, expected: &Option<Vec<u32>>| match expected {
                None => creation.get(field).is_none_or(Value::is_null),
                Some(exp) => creation
                    .get(field)
                    .and_then(Value::as_array)
                    .is_some_and(|arr| {
                        arr.iter()
                            .filter_map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()))
                            .collect::<Vec<_>>()
                            == *exp
                    }),
            };
            creation.get("uses").and_then(Value::as_u64).unwrap_or(1) == u64::from(*uses)
                && creation
                    .get("entire_party")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    == *entire_party
                && creation
                    .get("recover_hp_rate")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    == u64::from(*recover_hp_rate)
                && creation
                    .get("recover_hp")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    == u64::from(*recover_hp)
                && creation
                    .get("recover_sp_rate")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    == u64::from(*recover_sp_rate)
                && creation
                    .get("recover_sp")
                    .and_then(Value::as_u64)
                    .unwrap_or(0)
                    == u64::from(*recover_sp)
                && creation
                    .get("occasion_field")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    == *occasion_field
                && creation
                    .get("ko_only")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    == *ko_only
                && u32_vec_matches("cured_state_ids", cured_state_ids)
                && opt_u32_vec_matches("usable_actor_ids", usable_actor_ids)
                && opt_u32_vec_matches("usable_class_ids", usable_class_ids)
        }
    };

    if !creation_matches || !kind_matches || !refs_match {
        return Err(error(
            "proposal_operation_mismatch",
            "The ChangeSet item fields and database references must match the reviewed item proposal.",
        ));
    }
    Ok(())
}

/// Canonical single-source multi-error validator for `kind: "item"` (`R10.08-A`).
///
/// Both `proposal_validate` (via `mcp-server` thin adapter) and `project-core`
/// preview use this function as the sole source of truth.
pub fn validate_item_creation(
    context: &ProposalContextIndex,
    proposal: &Value,
    effective_encoding: Option<&str>,
    effective_encoding_source: &str,
) -> Vec<Value> {
    if proposal.pointer("/proposal/action").and_then(Value::as_str) != Some("create") {
        return Vec::new();
    }
    let mut errors = Vec::new();
    let Some(creation) = proposal
        .pointer("/proposal/creation")
        .and_then(Value::as_object)
    else {
        errors.push(json!({
            "code": "item_creation_missing",
            "field": "proposal.creation",
            "message": "A proposta de item deve conter o objeto tipado creation.",
        }));
        return errors;
    };

    // 1. default_profile
    if creation.get("default_profile").and_then(Value::as_str) != Some(ITEM_DEFAULT_PROFILE) {
        errors.push(json!({
            "code": "item_default_profile_invalid",
            "field": "creation.default_profile",
            "message": format!("default_profile deve ser '{ITEM_DEFAULT_PROFILE}'."),
        }));
    }

    // 2. new_item_id allocation
    let item_ids = context.database_record_ids.get("items");
    let next_item_id = item_ids
        .and_then(|ids| ids.iter().next_back().copied())
        .unwrap_or(0)
        .checked_add(1);
    match creation.get("new_item_id").and_then(Value::as_u64) {
        Some(raw_id) if raw_id > 0 && raw_id <= u64::from(MAX_ITEM_COUNT) => {
            let item_id = raw_id as u32;
            if item_ids.is_some_and(|ids| ids.contains(&item_id)) {
                errors.push(json!({
                    "code": "item_id_unavailable",
                    "field": "creation.new_item_id",
                    "id": item_id,
                    "message": "O ID de item proposto já está ocupado no snapshot autorizado.",
                }));
            } else if next_item_id != Some(item_id) {
                errors.push(json!({
                    "code": "item_id_not_next",
                    "field": "creation.new_item_id",
                    "id": item_id,
                    "next_item_id": next_item_id,
                    "message": "A criação experimental exige o próximo ID sequencial disponível no snapshot.",
                }));
            }
        }
        _ => {
            errors.push(json!({
                "code": "item_id_invalid",
                "field": "creation.new_item_id",
                "message": "new_item_id deve ser um inteiro entre 1 e 5000.",
            }));
        }
    }

    // 3. Encoding & text fields
    let encoding_req = creation
        .get("encoding")
        .and_then(Value::as_str)
        .unwrap_or("ascii");
    if let Some(name) = creation.get("name").and_then(Value::as_str) {
        if name.trim().is_empty() {
            errors.push(json!({
                "code": "item_name_empty",
                "field": "creation.name",
                "message": "O nome do item não pode ser vazio.",
            }));
        } else {
            match encode_item_text_bytes(
                name,
                encoding_req,
                effective_encoding,
                effective_encoding_source,
            ) {
                Ok(bytes) if bytes.len() > MAX_ITEM_NAME_BYTES => {
                    errors.push(json!({
                        "code": "item_name_too_long",
                        "field": "creation.name",
                        "max_bytes": MAX_ITEM_NAME_BYTES,
                        "message": "O nome do item excede o limite de 20 bytes.",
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
    } else {
        errors.push(json!({
            "code": "item_name_missing",
            "field": "creation.name",
            "message": "O nome do item é obrigatório.",
        }));
    }

    if let Some(desc) = creation.get("description").and_then(Value::as_str) {
        match encode_item_text_bytes(
            desc,
            encoding_req,
            effective_encoding,
            effective_encoding_source,
        ) {
            Ok(bytes) if bytes.len() > MAX_ITEM_DESCRIPTION_BYTES => {
                errors.push(json!({
                    "code": "item_description_too_long",
                    "field": "creation.description",
                    "max_bytes": MAX_ITEM_DESCRIPTION_BYTES,
                    "message": "A descrição do item excede o limite de 50 bytes.",
                }));
            }
            Err(err) => {
                errors.push(json!({
                    "code": err.code,
                    "field": "creation.description",
                    "message": err.message,
                }));
            }
            Ok(_) => {}
        }
    }

    // 4. Price
    if let Some(price_val) = creation.get("price") {
        let valid_price = price_val
            .as_u64()
            .is_some_and(|p| p <= u64::from(MAX_ITEM_PRICE));
        if !valid_price {
            errors.push(json!({
                "code": "item_price_out_of_range",
                "field": "creation.price",
                "message": "price deve estar entre 0 e 999999.",
            }));
        }
    }

    // 5. Discriminated item_type validation
    let item_type = creation.get("item_type").and_then(Value::as_str);
    let references = proposal
        .pointer("/proposal/database_references")
        .and_then(Value::as_array);
    let mut expected_refs = BTreeSet::<(&str, u32)>::new();

    match item_type {
        Some("common") => {
            let allowed_keys = [
                "new_item_id",
                "item_type",
                "name",
                "description",
                "price",
                "encoding",
                "default_profile",
            ];
            for key in creation.keys() {
                if !allowed_keys.contains(&key.as_str()) {
                    errors.push(json!({
                        "code": "item_common_unexpected_field",
                        "field": format!("creation.{key}"),
                        "message": format!("O campo '{key}' não é permitido para item_type 'common'."),
                    }));
                }
            }
        }
        Some("medicine") => {
            let allowed_keys = [
                "new_item_id",
                "item_type",
                "name",
                "description",
                "price",
                "encoding",
                "default_profile",
                "uses",
                "entire_party",
                "recover_hp_rate",
                "recover_hp",
                "recover_sp_rate",
                "recover_sp",
                "occasion_field",
                "ko_only",
                "cured_state_ids",
                "usable_actor_ids",
                "usable_class_ids",
            ];
            for key in creation.keys() {
                if !allowed_keys.contains(&key.as_str()) {
                    errors.push(json!({
                        "code": "item_medicine_unexpected_field",
                        "field": format!("creation.{key}"),
                        "message": format!("O campo '{key}' não é permitido para item_type 'medicine'."),
                    }));
                }
            }

            if let Some(uses_val) = creation.get("uses")
                && !uses_val
                    .as_u64()
                    .is_some_and(|u| u <= u64::from(MAX_ITEM_USES))
            {
                errors.push(json!({
                    "code": "item_uses_out_of_range",
                    "field": "creation.uses",
                    "message": "uses deve estar entre 0 (infinito) e 5.",
                }));
            }

            let check_u64_range =
                |field: &str, max: u64, code: &str, errors: &mut Vec<Value>| -> u64 {
                    match creation.get(field) {
                        None => 0,
                        Some(v) => match v.as_u64() {
                            Some(n) if n <= max => n,
                            _ => {
                                errors.push(json!({
                                    "code": code,
                                    "field": format!("creation.{field}"),
                                    "message": format!("{field} deve estar entre 0 e {max}."),
                                }));
                                0
                            }
                        },
                    }
                };

            let hp = check_u64_range(
                "recover_hp",
                u64::from(MAX_ITEM_RECOVER_HP),
                "item_recover_hp_out_of_range",
                &mut errors,
            );
            let hp_rate = check_u64_range(
                "recover_hp_rate",
                u64::from(MAX_ITEM_RECOVER_HP_RATE),
                "item_recover_hp_rate_out_of_range",
                &mut errors,
            );
            let sp = check_u64_range(
                "recover_sp",
                u64::from(MAX_ITEM_RECOVER_SP),
                "item_recover_sp_out_of_range",
                &mut errors,
            );
            let sp_rate = check_u64_range(
                "recover_sp_rate",
                u64::from(MAX_ITEM_RECOVER_SP_RATE),
                "item_recover_sp_rate_out_of_range",
                &mut errors,
            );

            let mut validate_ref_array = |field: &str, category: &'static str| -> usize {
                let Some(val) = creation.get(field) else {
                    return 0;
                };
                if val.is_null() {
                    return 0;
                }
                let Some(arr) = val.as_array() else {
                    errors.push(json!({
                        "code": "item_reference_list_invalid",
                        "field": format!("creation.{field}"),
                        "message": format!("{field} deve ser uma lista de IDs positivos."),
                    }));
                    return 0;
                };
                let mut seen = BTreeSet::new();
                for entry in arr {
                    let Some(id) = entry.as_u64().and_then(|v| u32::try_from(v).ok()) else {
                        errors.push(json!({
                            "code": "item_reference_id_invalid",
                            "field": format!("creation.{field}"),
                            "message": format!("{field} contém um ID inválido."),
                        }));
                        continue;
                    };
                    if id == 0 || id > MAX_ITEM_COUNT {
                        errors.push(json!({
                            "code": "item_reference_id_invalid",
                            "field": format!("creation.{field}"),
                            "id": id,
                            "message": "IDs referenciados devem estar entre 1 e 5000.",
                        }));
                        continue;
                    }
                    if !seen.insert(id) {
                        errors.push(json!({
                            "code": "item_reference_duplicate",
                            "field": format!("creation.{field}"),
                            "id": id,
                            "message": format!("ID {id} duplicado em {field}."),
                        }));
                        continue;
                    }
                    if !context
                        .database_record_ids
                        .get(category)
                        .is_some_and(|ids| ids.contains(&id))
                    {
                        errors.push(json!({
                            "code": "item_reference_not_found",
                            "field": format!("creation.{field}"),
                            "category": category,
                            "id": id,
                            "message": format!("O registro {category}:{id} não existe no snapshot autorizado."),
                        }));
                    } else {
                        expected_refs.insert((category, id));
                    }
                }
                arr.len()
            };

            let cured_count = validate_ref_array("cured_state_ids", "states");
            validate_ref_array("usable_actor_ids", "actors");
            validate_ref_array("usable_class_ids", "classes");

            if hp == 0 && hp_rate == 0 && sp == 0 && sp_rate == 0 && cured_count == 0 {
                errors.push(json!({
                    "code": "medicine_effect_missing",
                    "field": "creation",
                    "message": "Um item Medicine exige ao menos um efeito ativo (cura de HP, SP ou remoção de estado).",
                }));
            }
        }
        Some(other) => {
            errors.push(json!({
                "code": "item_type_unsupported",
                "field": "creation.item_type",
                "item_type": other,
                "message": format!("item_type '{other}' não é suportado na subfase R10.08-A (permitidos: 'common', 'medicine')."),
            }));
        }
        None => {
            errors.push(json!({
                "code": "item_type_missing",
                "field": "creation.item_type",
                "message": "creation.item_type é obrigatório.",
            }));
        }
    }

    // 6. Cross-check database_references against expected_refs
    if let Some(items) = references {
        let mut observed = BTreeSet::new();
        for item in items {
            let cat = item.get("category").and_then(Value::as_str);
            let id = item
                .get("id")
                .and_then(Value::as_u64)
                .and_then(|v| u32::try_from(v).ok());
            match (cat, id) {
                (Some(c), Some(i)) => {
                    if !observed.insert((c, i)) {
                        errors.push(json!({
                            "code": "item_database_reference_duplicate",
                            "field": "database_references",
                            "category": c,
                            "id": i,
                            "message": "Referência duplicada em database_references.",
                        }));
                    }
                }
                _ => {
                    errors.push(json!({
                        "code": "item_database_reference_invalid",
                        "field": "database_references",
                        "message": "Entrada inválida em database_references.",
                    }));
                }
            }
        }
        if observed != expected_refs {
            errors.push(json!({
                "code": "item_database_references_mismatch",
                "field": "database_references",
                "message": "database_references deve corresponder exatamente aos IDs de states, actors e classes selecionados no item.",
            }));
        }
    } else if !expected_refs.is_empty() {
        errors.push(json!({
            "code": "item_database_references_missing",
            "field": "database_references",
            "message": "database_references deve listar todos os estados, atores e classes referenciados.",
        }));
    }

    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn sample_context() -> ProposalContextIndex {
        let mut db_ids = BTreeMap::new();
        db_ids.insert("items".to_owned(), [1, 2].into_iter().collect());
        db_ids.insert("states".to_owned(), [1, 2].into_iter().collect());
        db_ids.insert("actors".to_owned(), [1].into_iter().collect());
        db_ids.insert("classes".to_owned(), [1].into_iter().collect());
        ProposalContextIndex {
            status: "ok".to_owned(),
            diagnostics: Vec::new(),
            maps: BTreeMap::new(),
            switch_ids: BTreeSet::new(),
            variable_ids: BTreeSet::new(),
            actor_ids: [1].into_iter().collect(),
            database_record_ids: db_ids,
            equipment_types: BTreeMap::new(),
            equipment_permissions: BTreeMap::new(),
            events: Vec::new(),
            asset_values: BTreeSet::new(),
            lcf_files: BTreeSet::new(),
        }
    }

    #[test]
    fn validate_item_creation_accepts_valid_common_and_medicine() {
        let ctx = sample_context();
        let common = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "common",
                    "name": "Rusty Gate Key",
                    "description": "Opens the gate",
                    "price": 0,
                    "encoding": "ascii",
                    "default_profile": ITEM_DEFAULT_PROFILE
                }
            }
        });
        assert!(validate_item_creation(&ctx, &common, None, "none").is_empty());

        let medicine = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "medicine",
                    "name": "Sunleaf Tonic",
                    "description": "Heals 80 HP and cures Poison",
                    "price": 120,
                    "encoding": "ascii",
                    "uses": 1,
                    "recover_hp": 80,
                    "occasion_field": true,
                    "cured_state_ids": [2],
                    "default_profile": ITEM_DEFAULT_PROFILE
                },
                "database_references": [
                    {"category": "states", "id": 2}
                ]
            }
        });
        assert!(validate_item_creation(&ctx, &medicine, None, "none").is_empty());
    }

    #[test]
    fn validate_item_creation_collects_multiple_errors_and_checks_encoding() {
        let ctx = sample_context();
        let invalid = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 2,
                    "item_type": "medicine",
                    "name": "",
                    "price": 1_000_000,
                    "uses": 9,
                    "cured_state_ids": [99],
                    "default_profile": "wrong"
                }
            }
        });
        let errors = validate_item_creation(&ctx, &invalid, None, "none");
        let codes: BTreeSet<&str> = errors
            .iter()
            .filter_map(|e| e.get("code").and_then(Value::as_str))
            .collect();
        assert!(codes.contains("item_default_profile_invalid"));
        assert!(codes.contains("item_id_unavailable"));
        assert!(codes.contains("item_name_empty"));
        assert!(codes.contains("item_price_out_of_range"));
        assert!(codes.contains("item_uses_out_of_range"));
        assert!(codes.contains("item_reference_not_found"));

        let non_ascii = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "common",
                    "name": "Chave Dourada",
                    "description": "Abre o portão",
                    "encoding": "windows-1252",
                    "default_profile": ITEM_DEFAULT_PROFILE
                }
            }
        });
        let enc_err = validate_item_creation(&ctx, &non_ascii, None, "none");
        assert_eq!(
            enc_err[0].get("code").and_then(Value::as_str),
            Some("project_encoding_unverified")
        );
        assert!(
            validate_item_creation(
                &ctx,
                &non_ascii,
                Some("windows-1252"),
                "editor_runtime_evidence"
            )
            .is_empty()
        );
    }

    #[test]
    fn validate_item_creation_rejects_unsupported_item_type_and_medicine_without_effect() {
        let ctx = sample_context();
        let weapon = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "weapon",
                    "name": "Iron Sword",
                    "default_profile": ITEM_DEFAULT_PROFILE
                }
            }
        });
        let err = validate_item_creation(&ctx, &weapon, None, "none");
        assert!(
            err.iter()
                .any(|e| e.get("code").and_then(Value::as_str) == Some("item_type_unsupported"))
        );

        let no_effect = json!({
            "kind": "item",
            "proposal": {
                "action": "create",
                "creation": {
                    "new_item_id": 3,
                    "item_type": "medicine",
                    "name": "Water",
                    "default_profile": ITEM_DEFAULT_PROFILE
                }
            }
        });
        let err2 = validate_item_creation(&ctx, &no_effect, None, "none");
        assert!(
            err2.iter()
                .any(|e| e.get("code").and_then(Value::as_str) == Some("medicine_effect_missing"))
        );
    }
}
