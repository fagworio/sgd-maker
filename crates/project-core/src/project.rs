use crate::change_set::{self, ChangeSet, ChangeSetContext, ExecutableOperation};
use crate::{inspect, lcf_audit};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

pub const CONTRACT_VERSION: &str = "1.0";
const MAX_SOURCE_FILE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_SOURCE_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;
const MAX_SOURCE_FILES: usize = 4096;
const MAX_RESPONSE_BYTES: usize = 256 * 1024;
const MAX_CHANGESET_BYTES: usize = 64 * 1024;
const DEFAULT_PAGE_SIZE: usize = 50;
const MAX_PAGE_SIZE: usize = 100;
const ENCODING_EVIDENCE_VERSION: &str = "1.0";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreError {
    pub code: &'static str,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct ProposalMapContext {
    pub id: u32,
    pub node_type: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct ProposalEventContext {
    pub map_id: u32,
    pub id: u32,
    pub x: Option<i32>,
    pub y: Option<i32>,
}

/// Snapshot-bound indexes used by proposal validation to avoid repeated reads and hashing.
#[derive(Debug, Clone)]
pub struct ProposalContextIndex {
    pub status: String,
    pub diagnostics: Vec<Value>,
    pub maps: BTreeMap<u32, ProposalMapContext>,
    pub actor_ids: BTreeSet<u32>,
    pub switch_ids: BTreeSet<u32>,
    pub variable_ids: BTreeSet<u32>,
    pub database_record_ids: BTreeMap<String, BTreeSet<u32>>,
    pub equipment_types: BTreeMap<u32, u32>,
    pub equipment_permissions: BTreeMap<u32, EquipmentPermissions>,
    pub events: Vec<ProposalEventContext>,
    pub asset_values: BTreeSet<String>,
    pub lcf_files: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquipmentPermissions {
    /// Bit index zero corresponds to database actor ID 1.
    pub actors: Option<Vec<bool>>,
    /// Bit index zero corresponds to database class ID 1.
    pub classes: Option<Vec<bool>>,
}

impl CoreError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for CoreError {}

fn bind_proposal_to_change_set(
    proposal: &Value,
    change_set: &ChangeSet,
    project_id: &str,
    project_revision: &str,
) -> Result<(), CoreError> {
    if proposal.get("project_id").and_then(Value::as_str) != Some(project_id) {
        return Err(CoreError::new(
            "proposal_project_mismatch",
            "A proposta não pertence ao projeto autorizado desta sessão.",
        ));
    }
    if proposal.get("project_revision").and_then(Value::as_str) != Some(project_revision) {
        return Err(CoreError::new(
            "proposal_revision_mismatch",
            "A proposta não corresponde à revisão atual do projeto autorizado.",
        ));
    }

    let [operation] = change_set.operations.as_slice() else {
        return Err(CoreError::new(
            "operation_count_unsupported",
            "O preview aceita exatamente uma operação.",
        ));
    };
    let payload = proposal.get("proposal").ok_or_else(|| {
        CoreError::new(
            "proposal_invalid",
            "A proposta não contém o objeto proposal.",
        )
    })?;
    let proposal_map_id = payload
        .get("map_id")
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok());

    let matches = match operation {
        ExecutableOperation::ReplaceActorName {
            actor_id,
            expected_name,
            name,
            ..
        } => {
            proposal.get("kind").and_then(Value::as_str) == Some("character")
                && payload.get("target_actor_id").and_then(Value::as_u64)
                    == Some(u64::from(*actor_id))
                && payload.get("current_name").and_then(Value::as_str)
                    == Some(expected_name.as_str())
                && payload.get("name").and_then(Value::as_str) == Some(name.as_str())
        }
        ExecutableOperation::CreateActor {
            new_actor_id,
            name,
            title,
            class_id,
            initial_level,
            final_level,
            parameter_curves,
            initial_equipment,
            skill_learnings,
            battler_animation_id,
            character_graphic,
            face_graphic,
            ..
        } => {
            let creation = payload.get("creation");
            let graphic_value = |graphic: Option<&change_set::ActorGraphicReference>| {
                graphic.map(|graphic| json!({"name": graphic.name, "index": graphic.index}))
            };
            let mut expected_resources = [
                character_graphic
                    .as_ref()
                    .map(|graphic| graphic.name.as_str()),
                face_graphic.as_ref().map(|graphic| graphic.name.as_str()),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
            expected_resources.sort_unstable();
            expected_resources.dedup();
            let proposal_resources = payload
                .get("resource_references")
                .and_then(Value::as_array)
                .and_then(|resources| {
                    resources
                        .iter()
                        .map(Value::as_str)
                        .collect::<Option<Vec<_>>>()
                });
            let mut proposal_resources = proposal_resources;
            if let Some(resources) = &mut proposal_resources {
                resources.sort_unstable();
            }
            let expected_database_references = class_id
                .map(|id| ("classes", id))
                .into_iter()
                .chain(initial_equipment.iter().flat_map(|equipment| {
                    [
                        ("equipment", equipment.weapon_id),
                        ("equipment", equipment.shield_id),
                        ("equipment", equipment.armor_id),
                        ("equipment", equipment.helmet_id),
                        ("equipment", equipment.accessory_id),
                    ]
                    .into_iter()
                    .filter_map(|(category, id)| id.map(|id| (category, id)))
                }))
                .chain(
                    skill_learnings
                        .iter()
                        .flatten()
                        .map(|learning| ("skills", learning.skill_id)),
                )
                .chain(battler_animation_id.map(|id| ("battler_animations", id)))
                .collect::<BTreeSet<_>>();
            let observed_database_references = payload
                .get("database_references")
                .and_then(Value::as_array)
                .map(|references| {
                    references
                        .iter()
                        .filter_map(|reference| {
                            let category = reference.get("category")?.as_str()?;
                            let id = reference
                                .get("id")?
                                .as_u64()
                                .and_then(|id| u32::try_from(id).ok())?;
                            Some((category.to_owned(), id))
                        })
                        .collect::<BTreeSet<_>>()
                });
            let expected_database_references = expected_database_references
                .into_iter()
                .map(|(category, id)| (category.to_owned(), id))
                .collect::<BTreeSet<_>>();
            let database_references_match = if expected_database_references.is_empty() {
                observed_database_references
                    .as_ref()
                    .is_none_or(|references| references.is_empty())
            } else {
                observed_database_references.as_ref() == Some(&expected_database_references)
                    && payload
                        .get("database_references")
                        .and_then(Value::as_array)
                        .is_some_and(|references| {
                            references.len() == expected_database_references.len()
                        })
            };
            let levels_match = match (initial_level, final_level) {
                (Some(initial), Some(final_level)) => {
                    creation
                        .and_then(|value| value.get("initial_level"))
                        .and_then(Value::as_u64)
                        == Some(u64::from(*initial))
                        && creation
                            .and_then(|value| value.get("final_level"))
                            .and_then(Value::as_u64)
                            == Some(u64::from(*final_level))
                }
                (None, None) => creation.is_some_and(|value| {
                    !value.as_object().is_some_and(|fields| {
                        fields.contains_key("initial_level") || fields.contains_key("final_level")
                    })
                }),
                _ => false,
            };
            let parameter_curves_match = match parameter_curves {
                Some(curves) => {
                    creation.and_then(|value| value.get("parameter_curves")) == Some(&json!(curves))
                }
                None => creation.is_some_and(|value| {
                    !value
                        .as_object()
                        .is_some_and(|fields| fields.contains_key("parameter_curves"))
                }),
            };
            let initial_equipment_match = match initial_equipment {
                Some(equipment) => {
                    creation.and_then(|value| value.get("initial_equipment"))
                        == Some(&json!(equipment))
                }
                None => creation.is_some_and(|value| {
                    !value
                        .as_object()
                        .is_some_and(|fields| fields.contains_key("initial_equipment"))
                }),
            };
            let skill_learnings_match = match skill_learnings {
                Some(learnings) => {
                    creation.and_then(|value| value.get("skill_learnings"))
                        == Some(&json!(learnings))
                }
                None => creation.is_some_and(|value| {
                    !value
                        .as_object()
                        .is_some_and(|fields| fields.contains_key("skill_learnings"))
                }),
            };
            let battler_animation_match = match battler_animation_id {
                Some(animation_id) => {
                    creation.and_then(|value| value.get("battler_animation_id"))
                        == Some(&json!(animation_id))
                }
                None => creation.is_some_and(|value| {
                    !value
                        .as_object()
                        .is_some_and(|fields| fields.contains_key("battler_animation_id"))
                }),
            };
            proposal.get("kind").and_then(Value::as_str) == Some("character")
                && payload.get("action").and_then(Value::as_str) == Some("create")
                && creation
                    .and_then(|value| value.get("new_actor_id"))
                    .and_then(Value::as_u64)
                    == Some(u64::from(*new_actor_id))
                && creation
                    .and_then(|value| value.get("name"))
                    .and_then(Value::as_str)
                    == Some(name.as_str())
                && creation
                    .and_then(|value| value.get("title"))
                    .and_then(Value::as_str)
                    == Some(title.as_str())
                && creation
                    .and_then(|value| value.get("class_id"))
                    .and_then(Value::as_u64)
                    == class_id.map(u64::from)
                && levels_match
                && parameter_curves_match
                && initial_equipment_match
                && skill_learnings_match
                && battler_animation_match
                && creation
                    .and_then(|value| value.get("default_profile"))
                    .and_then(Value::as_str)
                    == Some("rpgmaker2003-steam-1.1.2.1-blank-actor-v1")
                && creation.and_then(|value| value.get("character_graphic"))
                    == graphic_value(character_graphic.as_ref()).as_ref()
                && creation.and_then(|value| value.get("face_graphic"))
                    == graphic_value(face_graphic.as_ref()).as_ref()
                && payload
                    .get("attributes")
                    .and_then(Value::as_object)
                    .is_some_and(serde_json::Map::is_empty)
                && database_references_match
                && (expected_resources.is_empty() && payload.get("resource_references").is_none()
                    || proposal_resources.as_ref() == Some(&expected_resources))
        }
        ExecutableOperation::CreateNpcFromTemplate {
            map_id,
            source_event_id,
            name,
            x,
            y,
            dialogue_line,
            ..
        } => {
            proposal.get("kind").and_then(Value::as_str) == Some("npc")
                && proposal_map_id == Some(*map_id)
                && payload.get("template_event_id").and_then(Value::as_u64)
                    == Some(u64::from(*source_event_id))
                && payload.get("name").and_then(Value::as_str) == Some(name.as_str())
                && payload.get("x").and_then(Value::as_u64) == Some(u64::from(*x))
                && payload.get("y").and_then(Value::as_u64) == Some(u64::from(*y))
                && payload.get("dialogue_text").and_then(Value::as_str)
                    == Some(dialogue_line.as_str())
        }
        ExecutableOperation::ReplaceEventMessageLine {
            map_id,
            event_id,
            page_id,
            command_index,
            text,
            ..
        } => {
            let kind = proposal.get("kind").and_then(Value::as_str);
            matches!(kind, Some("npc" | "event"))
                && proposal_map_id == Some(*map_id)
                && payload.get("target_event_id").and_then(Value::as_u64)
                    == Some(u64::from(*event_id))
                && payload.get("target_page_id").and_then(Value::as_u64)
                    == Some(u64::from(*page_id))
                && u32::try_from(*command_index).ok().is_some_and(|expected| {
                    payload.get("target_command_index").and_then(Value::as_u64)
                        == Some(u64::from(expected))
                })
                && payload.get("dialogue_text").and_then(Value::as_str) == Some(text.as_str())
        }
        ExecutableOperation::CreateNpc {
            map_id,
            new_event_id,
            name,
            x,
            y,
            layer,
            origin,
            runtime_state,
            graphic,
            dialogue_text,
            pages,
            ..
        } => {
            let encoded_layer = serde_json::to_value(layer).ok();
            let encoded_origin = serde_json::to_value(origin).ok();
            let encoded_graphic = serde_json::to_value(graphic).ok();
            let requested_runtime_state = payload.get("runtime_state").cloned().and_then(|value| {
                serde_json::from_value::<crate::passability::RuntimeState>(value).ok()
            });
            proposal.get("kind").and_then(Value::as_str) == Some("npc")
                && proposal_map_id == Some(*map_id)
                && payload.get("new_event_id").and_then(Value::as_u64)
                    == Some(u64::from(*new_event_id))
                && payload.get("name").and_then(Value::as_str) == Some(name.as_str())
                && payload.get("x").and_then(Value::as_u64) == Some(u64::from(*x))
                && payload.get("y").and_then(Value::as_u64) == Some(u64::from(*y))
                && encoded_layer
                    .as_ref()
                    .is_some_and(|value| payload.get("layer") == Some(value))
                && encoded_origin
                    .as_ref()
                    .is_some_and(|value| payload.get("origin") == Some(value))
                && requested_runtime_state.as_ref() == Some(runtime_state)
                && encoded_graphic
                    .as_ref()
                    .is_some_and(|value| payload.get("graphic") == Some(value))
                && payload.get("dialogue_text").and_then(Value::as_str)
                    == Some(dialogue_text.as_str())
                && match pages {
                    Some(pages) => serde_json::to_value(pages)
                        .ok()
                        .is_some_and(|value| payload.get("pages") == Some(&value)),
                    None => payload.get("pages").is_none(),
                }
        }
        ExecutableOperation::CreateSkill {
            new_skill_id,
            name,
            skill_type,
            scope,
            sp_cost,
            animation_id,
            battler_animation_id,
            ..
        } => {
            let creation = payload.get("creation");
            proposal.get("kind").and_then(Value::as_str) == Some("skill")
                && payload.get("action").and_then(Value::as_str) == Some("create")
                && creation
                    .and_then(|value| value.get("new_skill_id"))
                    .and_then(Value::as_u64)
                    == Some(u64::from(*new_skill_id))
                && creation
                    .and_then(|value| value.get("name"))
                    .and_then(Value::as_str)
                    == Some(name.as_str())
                && creation
                    .and_then(|value| value.get("skill_type"))
                    .and_then(Value::as_u64)
                    == Some(u64::from(*skill_type))
                && creation
                    .and_then(|value| value.get("scope"))
                    .and_then(Value::as_u64)
                    == Some(u64::from(*scope))
                && creation
                    .and_then(|value| value.get("sp_cost"))
                    .and_then(Value::as_u64)
                    == Some(u64::from(*sp_cost))
                && creation
                    .and_then(|value| value.get("animation_id"))
                    .and_then(Value::as_u64)
                    == Some(u64::from(*animation_id))
                && creation
                    .and_then(|value| value.get("battler_animation_id"))
                    .and_then(Value::as_u64)
                    == battler_animation_id.map(u64::from)
        }
    };

    if !matches {
        return Err(CoreError::new(
            "proposal_operation_mismatch",
            "Mapa, alvo, texto e dados de criação do ChangeSet precisam corresponder aos campos executáveis explicitamente revisados na proposta.",
        ));
    }
    Ok(())
}

#[derive(Debug, Clone)]
struct SourceFile {
    relative_path: String,
    size: u64,
    sha256: String,
}

/// Local operator attestation backed by an editor-authored sample and a real Test Play.
/// It is intentionally bound to one canonical project identity and one exact revision.
/// MCP tool arguments cannot construct or modify this record; the QA process loads it
/// from its explicit startup configuration.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProjectEncodingEvidence {
    pub contract_version: String,
    pub project_id: String,
    pub project_revision: String,
    pub encoding: String,
    pub editor_version: String,
    pub runtime_version: String,
    pub source_project_id: String,
    pub source_project_revision: String,
    pub source_lmu_sha256: String,
    pub sample_lmu_path: String,
    pub sample_lmu_sha256: String,
    pub baseline_manifest_path: String,
    pub baseline_manifest_sha256: String,
    pub editor_binary_sha256: String,
    pub runtime_binary_sha256: String,
    pub editor_capture_path: String,
    pub editor_capture_sha256: String,
    pub test_play_capture_path: String,
    pub test_play_capture_sha256: String,
    pub punctuation_capture_path: String,
    pub punctuation_capture_sha256: String,
    pub probe_text: String,
    pub probe_bytes_hex: String,
    pub punctuation_text: String,
    pub punctuation_bytes_hex: String,
    pub test_play_confirmed: bool,
}

/// A transaction-store-verified link from a base editor/runtime profile to the
/// exact current project revision. MCP arguments cannot construct this value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectEncodingContinuity {
    pub project_id: String,
    pub base_revision: String,
    pub current_revision: String,
    pub encoding: String,
    pub evidence_sha256: String,
    pub transaction_ids: Vec<String>,
}

impl ProjectEncodingEvidence {
    pub fn validate(&self) -> Result<(), CoreError> {
        let encoding = encoding_rs::Encoding::for_label(self.encoding.trim().as_bytes())
            .ok_or_else(|| {
                CoreError::new(
                    "encoding_evidence_invalid",
                    "A evidência declara um encoding não suportado.",
                )
            })?;
        let (bytes, _, had_errors) = encoding.encode(&self.probe_text);
        let (punctuation_bytes, _, punctuation_errors) = encoding.encode(&self.punctuation_text);
        let checks = [
            (
                self.contract_version == ENCODING_EVIDENCE_VERSION,
                "contract_version",
            ),
            (is_sha256_identifier(&self.project_id), "project_id"),
            (
                is_sha256_identifier(&self.project_revision),
                "project_revision",
            ),
            (!self.editor_version.trim().is_empty(), "editor_version"),
            (!self.runtime_version.trim().is_empty(), "runtime_version"),
            (
                is_sha256_identifier(&self.source_project_id),
                "source_project_id",
            ),
            (
                is_sha256_identifier(&self.source_project_revision),
                "source_project_revision",
            ),
            (is_sha256_hex(&self.sample_lmu_sha256), "sample_lmu_sha256"),
            (is_sha256_hex(&self.source_lmu_sha256), "source_lmu_sha256"),
            (
                is_sha256_hex(&self.baseline_manifest_sha256),
                "baseline_manifest_sha256",
            ),
            (
                is_sha256_hex(&self.editor_binary_sha256),
                "editor_binary_sha256",
            ),
            (
                is_sha256_hex(&self.runtime_binary_sha256),
                "runtime_binary_sha256",
            ),
            (!self.editor_capture_path.is_empty(), "editor_capture_path"),
            (
                is_sha256_hex(&self.editor_capture_sha256),
                "editor_capture_sha256",
            ),
            (
                !self.test_play_capture_path.is_empty(),
                "test_play_capture_path",
            ),
            (
                is_sha256_hex(&self.test_play_capture_sha256),
                "test_play_capture_sha256",
            ),
            (
                !self.punctuation_capture_path.is_empty(),
                "punctuation_capture_path",
            ),
            (
                is_sha256_hex(&self.punctuation_capture_sha256),
                "punctuation_capture_sha256",
            ),
            (!self.sample_lmu_path.is_empty(), "sample_lmu_path"),
            (
                !self.baseline_manifest_path.is_empty(),
                "baseline_manifest_path",
            ),
            (!self.probe_text.is_empty(), "probe_text"),
            (is_hex(&self.probe_bytes_hex), "probe_bytes_hex"),
            (!self.punctuation_text.is_empty(), "punctuation_text"),
            (is_hex(&self.punctuation_bytes_hex), "punctuation_bytes_hex"),
            (!had_errors, "probe_text_unrepresentable"),
            (
                hex(bytes.as_ref()) == self.probe_bytes_hex.to_ascii_lowercase(),
                "probe_bytes_mismatch",
            ),
            (!punctuation_errors, "punctuation_text_unrepresentable"),
            (
                hex(punctuation_bytes.as_ref()) == self.punctuation_bytes_hex.to_ascii_lowercase(),
                "punctuation_bytes_mismatch",
            ),
            (
                encoding.name() == "windows-1252",
                "encoding_not_homologated",
            ),
            (
                self.source_project_id == self.project_id,
                "source_project_identity_mismatch",
            ),
            (
                self.source_project_revision == self.project_revision,
                "source_project_revision_mismatch",
            ),
            (self.test_play_confirmed, "test_play_not_confirmed"),
        ];
        if let Some((_, reason)) = checks.iter().find(|(valid, _)| !valid) {
            return Err(CoreError::new(
                "encoding_evidence_invalid",
                format!("A evidência de encoding não passou na validação de {reason}."),
            ));
        }
        Ok(())
    }

    fn matches(&self, project_id: &str, project_revision: &str) -> bool {
        self.project_id == project_id && self.project_revision == project_revision
    }

    pub fn evidence_sha256(&self) -> String {
        serde_json::to_vec(self)
            .map(|bytes| format!("sha256:{}", sha256(&bytes)))
            .unwrap_or_else(|_| "unavailable".to_owned())
    }
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn is_sha256_identifier(value: &str) -> bool {
    value.strip_prefix("sha256:").is_some_and(is_sha256_hex)
}

fn is_hex(value: &str) -> bool {
    !value.is_empty()
        && value.len().is_multiple_of(2)
        && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[derive(Debug)]
pub struct ProjectSession {
    root: PathBuf,
    project_id: String,
    revision: String,
    effective_encoding: Option<String>,
    encoding_source: String,
    encoding_evidence_sha256: Option<String>,
    encoding_evidence: Option<ProjectEncodingEvidence>,
    encoding_continuity: Option<ProjectEncodingContinuity>,
    sources: Vec<SourceFile>,
    inspection: OnceLock<inspect::InspectionSnapshot>,
}

impl ProjectSession {
    /// Authorizes one canonical project directory for the lifetime of this session.
    /// Tool arguments never select another project or accept an arbitrary filesystem path.
    pub fn open(project: impl AsRef<Path>) -> Result<Self, CoreError> {
        Self::open_with_encoding_evidence(project, None)
    }

    pub fn open_with_encoding_evidence(
        project: impl AsRef<Path>,
        encoding_evidence: Option<ProjectEncodingEvidence>,
    ) -> Result<Self, CoreError> {
        let root = fs::canonicalize(project.as_ref()).map_err(|_| {
            CoreError::new(
                "project_unavailable",
                "O projeto autorizado não está acessível.",
            )
        })?;
        if !root.is_dir() {
            return Err(CoreError::new(
                "project_not_directory",
                "O caminho autorizado não é uma pasta de projeto.",
            ));
        }
        let first_snapshot = source_manifest(&root)?;
        let sources = source_manifest(&root)?;
        if revision_hash(&first_snapshot) != revision_hash(&sources) {
            return Err(CoreError::new(
                "snapshot_inconsistent",
                "O projeto mudou enquanto a revisão era identificada; tente abrir a sessão novamente.",
            ));
        }
        let revision = revision_hash(&sources);
        let project_id = format!("sha256:{}", sha256(root.to_string_lossy().as_bytes()));
        let declared_encoding = project_encoding_from_ini(&root);
        let (effective_encoding, encoding_source, encoding_evidence_sha256) =
            resolve_project_encoding(
                declared_encoding,
                encoding_evidence.as_ref(),
                &project_id,
                &revision,
            );
        Ok(Self {
            root,
            project_id,
            revision,
            effective_encoding,
            encoding_source,
            encoding_evidence_sha256,
            encoding_evidence,
            encoding_continuity: None,
            sources,
            inspection: OnceLock::new(),
        })
    }

    /// Opens a snapshot using a continuity record returned by the transaction
    /// store's read-only lineage verifier.
    pub fn open_with_encoding_continuity(
        project: impl AsRef<Path>,
        continuity: ProjectEncodingContinuity,
    ) -> Result<Self, CoreError> {
        let mut session = Self::open(project)?;
        let encoding = encoding_rs::Encoding::for_label(continuity.encoding.trim().as_bytes())
            .ok_or_else(|| {
                CoreError::new(
                    "encoding_evidence_invalid",
                    "The verified encoding continuity record names an unsupported encoding.",
                )
            })?;
        if !is_sha256_identifier(&continuity.project_id)
            || !is_sha256_identifier(&continuity.base_revision)
            || !is_sha256_identifier(&continuity.current_revision)
            || !is_sha256_identifier(&continuity.evidence_sha256)
            || continuity.project_id != session.project_id
            || continuity.current_revision != session.revision
            || continuity.base_revision == continuity.current_revision
            || continuity.transaction_ids.is_empty()
            || continuity.transaction_ids.len() > 256
            || continuity.transaction_ids.iter().any(|transaction_id| {
                transaction_id.len() != 27
                    || !transaction_id.starts_with("tx-")
                    || !transaction_id[3..]
                        .bytes()
                        .all(|byte| byte.is_ascii_hexdigit())
            })
            || continuity
                .transaction_ids
                .iter()
                .collect::<BTreeSet<_>>()
                .len()
                != continuity.transaction_ids.len()
        {
            return Err(CoreError::new(
                "encoding_continuity_mismatch",
                "The verified encoding continuity record does not match the current project identity and revision.",
            ));
        }
        if let Some(declared) = session.effective_encoding.as_deref()
            && !declared.eq_ignore_ascii_case(encoding.name())
        {
            return Err(CoreError::new(
                "project_encoding_mismatch",
                "The verified editor/runtime encoding conflicts with RPG_RT.ini.",
            ));
        }
        session.effective_encoding = Some(encoding.name().to_owned());
        session.encoding_source = "editor_runtime_evidence_continuity".to_owned();
        session.encoding_evidence_sha256 = Some(continuity.evidence_sha256.clone());
        session.encoding_continuity = Some(continuity);
        Ok(session)
    }

    pub fn project_id(&self) -> &str {
        &self.project_id
    }

    pub fn project_name(&self) -> Result<Option<&str>, CoreError> {
        Ok(self
            .inspection_report()?
            .get("project_name")
            .and_then(Value::as_str))
    }

    pub fn project_revision(&self) -> &str {
        &self.revision
    }

    pub fn encoding_evidence_active(&self) -> bool {
        matches!(
            self.encoding_source.as_str(),
            "editor_runtime_evidence" | "editor_runtime_evidence_continuity"
        )
    }

    /// Computes the revision that would result from replacing one existing map
    /// file, without writing to the project. The source manifest format remains
    /// centralized here so transaction recovery can reject unrelated edits.
    pub fn revision_after_map_file_replacement(
        &self,
        relative_file: &str,
        planned_bytes: &[u8],
    ) -> Result<String, CoreError> {
        if !is_map_filename(relative_file) {
            return Err(CoreError::new(
                "source_file_invalid",
                "The map revision helper accepts only MapNNNN.lmu files.",
            ));
        }
        self.revision_after_authorized_lcf_file_replacement(relative_file, planned_bytes)
    }

    /// Computes a revision after replacing one explicitly supported root-level
    /// LCF source file. The filename remains allowlisted to maps and RPG_RT.ldb.
    pub fn revision_after_authorized_lcf_file_replacement(
        &self,
        relative_file: &str,
        planned_bytes: &[u8],
    ) -> Result<String, CoreError> {
        let overrides = BTreeMap::from([(relative_file.to_owned(), planned_bytes.to_vec())]);
        self.revision_with_authorized_lcf_file_overrides(&overrides)
    }

    /// Computes a project revision after replacing several existing map files,
    /// without writing them. This is used to verify a transaction chain backwards
    /// from the live snapshot using the exact staged before-bytes.
    pub fn revision_with_map_file_overrides(
        &self,
        overrides: &BTreeMap<String, Vec<u8>>,
    ) -> Result<String, CoreError> {
        if overrides.keys().any(|filename| !is_map_filename(filename)) {
            return Err(CoreError::new(
                "source_file_invalid",
                "The map revision helper accepts only MapNNNN.lmu files.",
            ));
        }
        self.revision_with_authorized_lcf_file_overrides(overrides)
    }

    /// Reconstructs a project revision from a bounded set of existing root-level
    /// map files and/or RPG_RT.ldb. LMT and arbitrary project paths are excluded.
    pub fn revision_with_authorized_lcf_file_overrides(
        &self,
        overrides: &BTreeMap<String, Vec<u8>>,
    ) -> Result<String, CoreError> {
        self.ensure_unchanged()?;
        let mut planned_sources = self.sources.clone();
        for (relative_file, planned_bytes) in overrides {
            if !is_authorized_revision_filename(relative_file) {
                return Err(CoreError::new(
                    "source_file_invalid",
                    "A revisão planejada aceita somente MapNNNN.lmu e RPG_RT.ldb na raiz do projeto.",
                ));
            }
            let Some(source) = planned_sources
                .iter_mut()
                .find(|source| source.relative_path == *relative_file)
            else {
                return Err(CoreError::new(
                    "source_file_invalid",
                    "O mapa indicado não pertence ao snapshot autorizado.",
                ));
            };
            source.size = planned_bytes.len() as u64;
            source.sha256 = sha256(planned_bytes);
        }
        Ok(revision_hash(&planned_sources))
    }

    /// Reopens the same canonical project directory and captures a stable revision.
    /// This refreshes in-memory context only; it never writes project files or changes roots.
    pub fn refresh(&self) -> Result<Self, CoreError> {
        if let Some(continuity) = self.encoding_continuity.as_ref() {
            let refreshed = Self::open(&self.root)?;
            if refreshed.project_id != self.project_id {
                return Err(CoreError::new(
                    "project_identity_changed",
                    "A identidade do projeto autorizado mudou; a sessão não foi atualizada.",
                ));
            }
            if refreshed.project_revision() == continuity.current_revision {
                return Self::open_with_encoding_continuity(&self.root, continuity.clone());
            }
            return Ok(refreshed);
        }
        let refreshed =
            Self::open_with_encoding_evidence(&self.root, self.encoding_evidence.clone())?;
        if refreshed.project_id != self.project_id {
            return Err(CoreError::new(
                "project_identity_changed",
                "A identidade do projeto autorizado mudou; a sessão não foi atualizada.",
            ));
        }
        Ok(refreshed)
    }

    pub fn project_inspect(&self) -> Result<Value, CoreError> {
        let report = self.inspection_report()?;
        let arrays = [
            "maps",
            "actors",
            "classes",
            "skills",
            "items",
            "enemies",
            "troops",
            "states",
            "animations",
            "battler_animations",
            "switches",
            "variables",
            "events",
            "references",
        ];
        let mut counts = serde_json::Map::new();
        for field in arrays {
            counts.insert(
                field.to_string(),
                json!(
                    report
                        .get(field)
                        .and_then(Value::as_array)
                        .map_or(0, Vec::len)
                ),
            );
        }
        self.bounded_envelope(json!({
            "status": report.get("status").cloned().unwrap_or(Value::Null),
            "engine": report.get("engine").cloned().unwrap_or(Value::Null),
            "engine_version": report.get("engine_version").cloned().unwrap_or(Value::Null),
            "liblcf_version": report.get("liblcf_version").cloned().unwrap_or(Value::Null),
            "project_name": report.get("project_name").cloned().unwrap_or(Value::Null),
            "player_start": report.get("player_start").cloned().unwrap_or(Value::Null),
            "text_encoding": {
                "effective": self.effective_encoding,
                "source": self.encoding_source,
                "evidence_sha256": self.encoding_evidence_sha256,
                "base_project_revision": self.encoding_continuity
                    .as_ref()
                    .map(|continuity| continuity.base_revision.as_str())
                    .or_else(|| self.encoding_evidence.as_ref().map(|evidence| evidence.project_revision.as_str())),
                "verified_transaction_ids": self.encoding_continuity
                    .as_ref()
                    .map(|continuity| continuity.transaction_ids.as_slice()),
            },
            "counts": Value::Object(counts),
            "diagnostics": report.get("diagnostics").cloned().unwrap_or_else(|| json!([])),
        }))
    }

    pub fn map_list(&self, offset: usize, limit: Option<usize>) -> Result<Value, CoreError> {
        self.list_field("maps", offset, limit)
    }

    pub fn map_read(&self, id: u32) -> Result<Value, CoreError> {
        let report = self.inspection_report()?;
        let map = find_by_id(report, "maps", id)?;
        let events = report
            .get("events")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|event| event.get("map_id").and_then(Value::as_u64) == Some(u64::from(id)))
            .map(|event| {
                json!({
                    "id": event.get("id"),
                    "name": event.get("name"),
                    "x": event.get("x"),
                    "y": event.get("y"),
                    "pages": event.get("pages"),
                    "commands": event.get("commands"),
                })
            })
            .collect::<Vec<_>>();
        self.bounded_envelope(json!({ "map": map, "events": events }))
    }

    pub fn map_passability(
        &self,
        query: &crate::passability::MapPassabilityQuery,
    ) -> Result<Value, CoreError> {
        let snapshot = self.inspection_snapshot()?;
        let analysis = crate::passability::analyze(&snapshot.passability, &snapshot.report, query)
            .map_err(|(code, message)| CoreError::new(code, message))?;
        self.ensure_unchanged()?;
        self.bounded_envelope(analysis)
    }

    /// Plans a new, minimal NPC event from typed fields without serializing or
    /// writing LCF. All source records come from this session's stable snapshot.
    pub fn plan_npc_candidate(
        &self,
        request: crate::npc_authoring::NpcCandidateRequest,
    ) -> Result<crate::npc_authoring::NpcCandidatePlan, CoreError> {
        use crate::passability::{MapPassabilityQuery, QueryMode};

        self.ensure_unchanged()?;
        let report = self.inspection_report()?;
        let map = find_by_id(report, "maps", request.map_id)?;
        let existing_events = report
            .get("events")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|event| {
                event.get("map_id").and_then(Value::as_u64) == Some(u64::from(request.map_id))
            })
            .cloned()
            .collect::<Vec<_>>();
        if event_occupies_position_in(
            report,
            request.map_id,
            request.position.x,
            request.position.y,
        ) {
            return Err(CoreError::new(
                "npc_position_occupied",
                "A posição já contém um evento no snapshot do mapa.",
            ));
        }

        let width = map
            .get("width")
            .and_then(Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| {
                CoreError::new(
                    "map_dimensions_unknown",
                    "As dimensões do mapa não estão disponíveis.",
                )
            })?;
        let height = map
            .get("height")
            .and_then(Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| {
                CoreError::new(
                    "map_dimensions_unknown",
                    "As dimensões do mapa não estão disponíveis.",
                )
            })?;
        let route_steps = crate::npc_authoring::npc_route_steps(
            request.position,
            request.movement,
            request.movement_route.as_ref(),
            width,
            height,
        )
        .map_err(|error| CoreError::new(error.code, error.message))?;
        let mut route_passability = Vec::with_capacity(route_steps.len());
        for step in &route_steps {
            let query = MapPassabilityQuery {
                map_id: request.map_id,
                mode: QueryMode::Move,
                direction: Some(step.direction),
                from: Some(step.from),
                to: Some(step.to),
                start: None,
                goal: None,
                center: None,
                origin: None,
                radius: None,
                candidate_limit: None,
                hypothetical_blocked_positions: Vec::new(),
                runtime_state: request.runtime_state.clone(),
                max_nodes: None,
            };
            route_passability.push(self.map_passability(&query)?);
        }

        let query = MapPassabilityQuery {
            map_id: request.map_id,
            mode: QueryMode::Candidates,
            direction: None,
            from: None,
            to: None,
            start: None,
            goal: None,
            center: Some(request.position),
            origin: Some(request.origin),
            radius: Some(0),
            candidate_limit: Some(1),
            hypothetical_blocked_positions: Vec::new(),
            runtime_state: request.runtime_state.clone(),
            max_nodes: Some(10_000),
        };
        let passability = self.map_passability(&query)?;
        let plan = crate::npc_authoring::build_candidate(
            request,
            self.project_id(),
            self.project_revision(),
            map,
            &existing_events,
            crate::npc_authoring::NpcCandidatePassabilityInput::new(
                &passability,
                &route_passability,
            ),
            |filename| character_asset_reference_exists_in(report, filename),
        )
        .map_err(|error| CoreError::new(error.code, error.message))?;
        self.ensure_unchanged()?;
        Ok(plan)
    }

    pub fn event_read(&self, map_id: u32, event_id: u32) -> Result<Value, CoreError> {
        let report = self.inspection_report()?;
        let event = report
            .get("events")
            .and_then(Value::as_array)
            .and_then(|events| {
                events.iter().find(|event| {
                    event.get("map_id").and_then(Value::as_u64) == Some(u64::from(map_id))
                        && event.get("id").and_then(Value::as_u64) == Some(u64::from(event_id))
                })
            })
            .cloned()
            .ok_or_else(|| CoreError::new("event_not_found", "O evento solicitado não existe."))?;
        self.bounded_envelope(json!({ "event": event }))
    }

    pub fn actor_list(&self, offset: usize, limit: Option<usize>) -> Result<Value, CoreError> {
        self.list_field_with("actors", offset, limit, actor_summary)
    }

    pub fn actor_read(&self, id: u32) -> Result<Value, CoreError> {
        let report = self.inspection_report()?;
        self.bounded_envelope(json!({ "actor": find_by_id(report, "actors", id)? }))
    }

    /// Lists one typed RPG_RT.ldb catalog. Equipment is the subset of Item
    /// records with a liblcf item type for weapon, shield, armor, helmet, or
    /// accessory (1 through 5).
    pub fn database_catalog_list(
        &self,
        category: &str,
        offset: usize,
        requested_limit: Option<usize>,
    ) -> Result<Value, CoreError> {
        let limit = requested_limit.unwrap_or(DEFAULT_PAGE_SIZE);
        if limit == 0 || limit > MAX_PAGE_SIZE {
            return Err(CoreError::new(
                "invalid_page_size",
                "O limite deve estar entre 1 e 100 itens.",
            ));
        }
        let (field, equipment_only) = database_category_field(category)?;
        let report = self.inspection_report()?;
        let all = report.get(field).and_then(Value::as_array).ok_or_else(|| {
            CoreError::new("inspection_unavailable", "O catálogo não está disponível.")
        })?;
        let filtered = if equipment_only {
            all.iter()
                .filter(|item| {
                    item.get("item_type")
                        .and_then(Value::as_i64)
                        .is_some_and(|item_type| (1..=5).contains(&item_type))
                })
                .collect::<Vec<_>>()
        } else {
            all.iter().collect::<Vec<_>>()
        };
        let items = filtered
            .iter()
            .skip(offset)
            .take(limit)
            .map(|item| (*item).clone())
            .collect::<Vec<_>>();
        self.bounded_envelope(json!({
            "category": category,
            "items": items,
            "pagination": {
                "offset": offset,
                "limit": limit,
                "total": filtered.len(),
                "has_more": offset.saturating_add(limit) < filtered.len(),
            }
        }))
    }

    /// Reads one known typed record from the pinned semantic snapshot.
    pub fn database_record_read(&self, category: &str, id: u32) -> Result<Value, CoreError> {
        let (field, equipment_only) = database_category_field(category)?;
        let snapshot = self.inspection_snapshot()?;
        let report = &snapshot.report;
        let records = report.get(field).and_then(Value::as_array).ok_or_else(|| {
            CoreError::new("inspection_unavailable", "O catálogo não está disponível.")
        })?;
        let mut matching = records
            .iter()
            .filter(|record| record.get("id").and_then(Value::as_u64) == Some(u64::from(id)));
        let mut record = matching
            .next()
            .cloned()
            .ok_or_else(|| CoreError::new("item_not_found", "O registro solicitado não existe."))?;
        if matching.next().is_some() {
            return Err(CoreError::new(
                "ambiguous_record_id",
                "O snapshot contém IDs duplicados nesta categoria; o registro não pode ser selecionado com segurança.",
            ));
        }
        if equipment_only
            && !record
                .get("item_type")
                .and_then(Value::as_i64)
                .is_some_and(|item_type| (1..=5).contains(&item_type))
        {
            return Err(CoreError::new(
                "item_not_found",
                "O ID não corresponde a um registro de equipamento.",
            ));
        }
        if category == "battler_animations" {
            let poses = snapshot
                .battler_animation_poses
                .get(&id)
                .cloned()
                .unwrap_or_default();
            let fields = record.as_object_mut().ok_or_else(|| {
                CoreError::new(
                    "inspection_unavailable",
                    "O registro de animação não tem a estrutura esperada.",
                )
            })?;
            fields.insert(
                "poses".to_owned(),
                serde_json::to_value(poses).map_err(|_| {
                    CoreError::new(
                        "inspection_unavailable",
                        "As poses da animação não puderam ser serializadas.",
                    )
                })?,
            );
        }
        self.bounded_envelope(json!({ "category": category, "record": record }))
    }

    /// Checks IDs against the semantic snapshot without exposing collection internals to clients.
    pub fn record_exists(&self, collection: &str, id: u32) -> Result<bool, CoreError> {
        let field = match collection {
            "actors" | "switches" | "variables" => collection,
            _ => {
                return Err(CoreError::new(
                    "unsupported_record_collection",
                    "A coleção solicitada não pode ser consultada por ID.",
                ));
            }
        };
        let report = self.inspection_report()?;
        let exists = record_exists_in(report, field, id);
        self.ensure_unchanged()?;
        Ok(exists)
    }

    pub fn event_occupies_position(&self, map_id: u32, x: u32, y: u32) -> Result<bool, CoreError> {
        let report = self.inspection_report()?;
        let occupied = event_occupies_position_in(report, map_id, x, y);
        self.ensure_unchanged()?;
        Ok(occupied)
    }

    pub fn asset_reference_exists(&self, value: &str) -> Result<bool, CoreError> {
        let report = self.inspection_report()?;
        let exists = asset_reference_exists_in(report, value);
        self.ensure_unchanged()?;
        Ok(exists)
    }

    pub fn lcf_source_exists(&self, relative_path: &str) -> Result<bool, CoreError> {
        let exists = self
            .sources
            .iter()
            .any(|source| source.relative_path == relative_path);
        if !exists {
            return Ok(false);
        }
        let _ = self.authorized_lcf_path(relative_path)?;
        self.ensure_unchanged()?;
        Ok(true)
    }

    pub fn switch_list(&self, offset: usize, limit: Option<usize>) -> Result<Value, CoreError> {
        self.list_field("switches", offset, limit)
    }

    pub fn variable_list(&self, offset: usize, limit: Option<usize>) -> Result<Value, CoreError> {
        self.list_field("variables", offset, limit)
    }

    /// Reports conservative switch-reference mentions from converted event data.
    pub fn switch_usage(
        &self,
        switch_id: Option<u32>,
        offset: usize,
        requested_limit: Option<usize>,
    ) -> Result<Value, CoreError> {
        self.state_usage(
            inspect::StateUsageKind::Switch,
            switch_id,
            offset,
            requested_limit,
        )
    }

    /// Reports conservative variable-reference mentions from converted event data.
    pub fn variable_usage(
        &self,
        variable_id: Option<u32>,
        offset: usize,
        requested_limit: Option<usize>,
    ) -> Result<Value, CoreError> {
        self.state_usage(
            inspect::StateUsageKind::Variable,
            variable_id,
            offset,
            requested_limit,
        )
    }

    fn state_usage(
        &self,
        kind: inspect::StateUsageKind,
        id: Option<u32>,
        offset: usize,
        requested_limit: Option<usize>,
    ) -> Result<Value, CoreError> {
        let limit = requested_limit.unwrap_or(DEFAULT_PAGE_SIZE);
        if limit == 0 || limit > MAX_PAGE_SIZE {
            return Err(CoreError::new(
                "invalid_page_size",
                "O limite deve estar entre 1 e 100 itens.",
            ));
        }

        let snapshot = self.inspection_snapshot()?;
        let report = &snapshot.report;
        let (records_field, record_field, scan) = match kind {
            inspect::StateUsageKind::Switch => ("switches", "switch", &snapshot.switch_usage_scan),
            inspect::StateUsageKind::Variable => {
                ("variables", "variable", &snapshot.variable_usage_scan)
            }
        };
        let records = report
            .get(records_field)
            .and_then(Value::as_array)
            .ok_or_else(|| {
                CoreError::new(
                    "inspection_unavailable",
                    "A lista solicitada não está disponível.",
                )
            })?;
        if let Some(id) = id {
            if id == 0 {
                return Err(CoreError::new(
                    if matches!(kind, inspect::StateUsageKind::Switch) {
                        "invalid_switch_id"
                    } else {
                        "invalid_variable_id"
                    },
                    "O ID deve ser maior que zero.",
                ));
            }
            find_by_id(report, records_field, id)?;
        }

        let validation = self.project_validate()?;
        let validation_complete = validation
            .get("data")
            .and_then(|data| data.get("status"))
            .and_then(Value::as_str)
            == Some("ok");
        let expected_sources = self
            .sources
            .iter()
            .filter(|source| {
                Path::new(&source.relative_path)
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| {
                        matches!(extension.to_ascii_lowercase().as_str(), "ldb" | "lmu")
                    })
            })
            .count();
        let scan_complete = scan.parse_complete
            && report.get("status").and_then(Value::as_str) == Some("ok")
            && report
                .get("diagnostics")
                .and_then(Value::as_array)
                .is_some_and(Vec::is_empty)
            && validation_complete
            && scan.scanned_sources.len() == expected_sources;
        let basis = match kind {
            inspect::StateUsageKind::Switch => {
                "all converted RPG_RT.ldb and LMU explicit switch fields, event page switch conditions, and event-command parameters; numeric parameter equality is deliberately treated as a possible reference"
            }
            inspect::StateUsageKind::Variable => {
                "all converted RPG_RT.ldb and LMU event commands, page variable conditions, and \\V[n] text escapes; numeric parameter equality is deliberately treated as a possible reference"
            }
        };
        let scan_info = json!({
            "complete": scan_complete,
            "basis": basis,
            "scanned_sources": scan.scanned_sources,
            "diagnostics": scan.diagnostics,
            "structural_validation": if validation_complete { "ok" } else { "review_required" },
        });

        if let Some(id) = id {
            let record = scan.by_id.get(&id).cloned().unwrap_or_default();
            let reference_status = state_reference_status(record.mention_count, scan_complete);
            let references = record
                .references
                .iter()
                .map(|mention| {
                    json!({
                        "source": mention.source,
                        "owner_kind": mention.owner_kind,
                        "owner_id": mention.owner_id,
                        "page_id": mention.page_id,
                        "command_index": mention.command_index,
                        "command_code": mention.command_code,
                        "parameter_index": mention.parameter_index,
                        "match_kind": mention.match_kind,
                    })
                })
                .collect::<Vec<_>>();
            self.ensure_unchanged()?;
            let mut result = serde_json::Map::new();
            result.insert("scan".to_owned(), scan_info);
            result.insert(
                record_field.to_owned(),
                find_by_id(report, records_field, id)?.clone(),
            );
            result.insert("reference_status".to_owned(), json!(reference_status));
            result.insert("reference_count".to_owned(), json!(record.mention_count));
            result.insert("references".to_owned(), json!(references));
            result.insert(
                "references_truncated".to_owned(),
                json!(record.mention_count > record.references.len()),
            );
            return self.bounded_envelope(Value::Object(result));
        }

        let items = records
            .iter()
            .skip(offset)
            .take(limit)
            .map(|item| {
                let id = item
                    .get("id")
                    .and_then(Value::as_u64)
                    .and_then(|id| u32::try_from(id).ok());
                let usage = id
                    .and_then(|id| scan.by_id.get(&id))
                    .cloned()
                    .unwrap_or_default();
                let mut summary = serde_json::Map::new();
                if let Some(object) = item.as_object() {
                    for field in ["id", "name"] {
                        if let Some(value) = object.get(field) {
                            summary.insert(field.to_owned(), value.clone());
                        }
                    }
                }
                summary.insert("reference_count".to_owned(), json!(usage.mention_count));
                summary.insert(
                    "reference_status".to_owned(),
                    json!(state_reference_status(usage.mention_count, scan_complete)),
                );
                Value::Object(summary)
            })
            .collect::<Vec<_>>();
        self.ensure_unchanged()?;
        self.bounded_envelope(json!({
            "scan": scan_info,
            "items": items,
            "pagination": {
                "offset": offset,
                "limit": limit,
                "total": records.len(),
                "has_more": offset.saturating_add(limit) < records.len(),
            }
        }))
    }

    pub fn asset_list(&self, offset: usize, limit: Option<usize>) -> Result<Value, CoreError> {
        self.list_field("references", offset, limit)
    }

    pub fn lcf_audit(&self, relative_path: &str) -> Result<Value, CoreError> {
        self.ensure_unchanged()?;
        let path = self.authorized_lcf_path(relative_path)?;
        let report = lcf_audit::audit_value(&path);
        self.ensure_unchanged()?;
        let summary = json!({
            "status": report.get("status"),
            "format": report.get("format"),
            "schema_reference": report.get("schema_reference"),
            "file_bytes": report.get("file_bytes"),
            "chunk_count": report.get("chunks").and_then(Value::as_array).map_or(0, Vec::len),
            "unknown_chunks": report.get("unknown_chunks"),
            "opaque_payloads": report.get("opaque_payloads"),
            "termination": report.get("termination"),
            "diagnostics": report.get("diagnostics"),
            "chunks": report.get("chunks").and_then(Value::as_array).map(|chunks| {
                let selected = chunks.iter().take(100).cloned().collect::<Vec<_>>();
                json!({ "items": selected, "truncated": chunks.len() > 100 })
            }),
        });
        self.bounded_envelope(json!({ "path": relative_path, "audit": summary }))
    }

    /// Plans a single ChangeSet against the authorized map bytes without staging or writing.
    /// The response contains hashes and a bounded diff summary, never the planned LMU bytes.
    pub fn change_set_preview(
        &self,
        proposal: &Value,
        change_set_json: &[u8],
    ) -> Result<Value, CoreError> {
        let preview = self.change_set_plan(proposal, change_set_json)?;
        self.bounded_envelope(json!({
            "project_id": preview.project_id,
            "project_revision": preview.project_revision,
            "proposal_sha256": preview.proposal_sha256,
            "source_file": preview.source_file,
            "operation": preview.operation,
            "before_sha256": preview.before_sha256,
            "after_sha256": preview.after_sha256,
            "diff": {
                "first_changed_offset": preview.diff.first_changed_offset,
                "bytes_removed": preview.diff.bytes_removed,
                "bytes_added": preview.diff.bytes_added,
            },
            "readback_status": preview.readback_status,
            "staging_status": preview.staging_status,
            "write_applied": preview.write_applied,
            "human_approval_required": preview.human_approval_required,
            "passability_verified": false,
        }))
    }

    /// Builds the verified in-memory bytes consumed by the separate transaction store.
    /// Callers must validate the conceptual proposal before requesting this executable plan.
    pub fn change_set_plan(
        &self,
        proposal: &Value,
        change_set_json: &[u8],
    ) -> Result<change_set::ChangePreview, CoreError> {
        let proposal_bytes = serde_json::to_vec(proposal).map_err(|_| {
            CoreError::new("proposal_invalid", "A proposta não pôde ser serializada.")
        })?;
        if proposal_bytes.len() > MAX_CHANGESET_BYTES {
            return Err(CoreError::new(
                "proposal_too_large",
                "A proposta excede o limite de 64 KiB do preview.",
            ));
        }
        if change_set_json.len() > MAX_CHANGESET_BYTES {
            return Err(CoreError::new(
                "changeset_too_large",
                "O ChangeSet excede o limite de 64 KiB do preview.",
            ));
        }
        self.ensure_unchanged()?;

        let change_set: ChangeSet = serde_json::from_slice(change_set_json).map_err(|_| {
            CoreError::new(
                "changeset_invalid",
                "O ChangeSet não corresponde ao contrato executável suportado.",
            )
        })?;
        bind_proposal_to_change_set(proposal, &change_set, &self.project_id, &self.revision)?;
        if matches!(
            change_set.operations.as_slice(),
            [ExecutableOperation::ReplaceActorName { .. }
                | ExecutableOperation::CreateActor { .. }
                | ExecutableOperation::CreateSkill { .. }]
        ) {
            const SOURCE_FILE: &str = "RPG_RT.ldb";
            let source = self
                .sources
                .iter()
                .find(|source| source.relative_path == SOURCE_FILE)
                .ok_or_else(|| {
                    CoreError::new(
                        "database_file_not_found",
                        "The authorized RPG_RT.ldb is not present in this project snapshot.",
                    )
                })?;
            let path = self.authorized_lcf_path(SOURCE_FILE)?;
            let source_ldb = fs::read(&path).map_err(|_| {
                CoreError::new(
                    "file_unavailable",
                    "The authorized RPG_RT.ldb is not accessible for preview.",
                )
            })?;
            if source_ldb.len() as u64 != source.size || sha256(&source_ldb) != source.sha256 {
                return Err(CoreError::new(
                    "snapshot_inconsistent",
                    "RPG_RT.ldb changed while the database operation preview was being prepared.",
                ));
            }
            if let [
                ExecutableOperation::CreateActor {
                    new_actor_id,
                    class_id,
                    initial_equipment: Some(equipment),
                    ..
                },
            ] = change_set.operations.as_slice()
            {
                validate_actor_equipment_compatibility(
                    *new_actor_id,
                    *class_id,
                    *equipment,
                    &self.proposal_context_index()?,
                )?;
            }
            if let [
                ExecutableOperation::CreateSkill {
                    new_skill_id,
                    skill_type,
                    switch_id,
                    animation_id,
                    battler_animation_id,
                    ..
                },
            ] = change_set.operations.as_slice()
            {
                validate_skill_creation_context(
                    *new_skill_id,
                    *skill_type,
                    *switch_id,
                    *animation_id,
                    *battler_animation_id,
                    &self.proposal_context_index()?,
                )?;
            }
            let preview = change_set::plan_change_set(
                change_set_json,
                &ChangeSetContext {
                    project_id: &self.project_id,
                    project_revision: &self.revision,
                    proposal,
                    map_id: 0,
                    source_file: SOURCE_FILE,
                    effective_encoding: self.effective_encoding.as_deref(),
                    effective_encoding_source: &self.encoding_source,
                    encoding_evidence_sha256: self.encoding_evidence_sha256.as_deref(),
                    source_lmu: &source_ldb,
                    npc_candidate: None,
                    available_switch_ids: None,
                    available_variable_ids: None,
                },
            )
            .map_err(|error| CoreError::new(error.code, error.message))?;
            self.ensure_unchanged()?;
            return Ok(preview);
        }
        let npc_candidate = match change_set.operations.as_slice() {
            [
                ExecutableOperation::CreateNpc {
                    map_id,
                    new_event_id,
                    name,
                    x,
                    y,
                    layer,
                    origin,
                    runtime_state,
                    graphic,
                    pages,
                    ..
                },
            ] => {
                let (movement, movement_route) = pages
                    .as_ref()
                    .and_then(|pages| pages.first())
                    .map(|page| (page.movement, page.movement_route.clone()))
                    .unwrap_or((crate::lcf_lossless::NpcMovement::Stationary, None));
                Some(
                    self.plan_npc_candidate(crate::npc_authoring::NpcCandidateRequest {
                        project_id: change_set.project_id.clone(),
                        project_revision: change_set.project_revision.clone(),
                        map_id: *map_id,
                        event_id: *new_event_id,
                        name: name.clone(),
                        position: crate::passability::Position { x: *x, y: *y },
                        layer: *layer,
                        origin: *origin,
                        movement,
                        movement_route,
                        runtime_state: runtime_state.clone(),
                        graphic: Some(graphic.clone()),
                    })?,
                )
            }
            _ => None,
        };
        let map_id = change_set::target_map_id(change_set_json)
            .map_err(|error| CoreError::new(error.code, error.message))?;
        let proposal_map_id = proposal
            .pointer("/proposal/map_id")
            .and_then(Value::as_u64)
            .and_then(|id| u32::try_from(id).ok())
            .ok_or_else(|| {
                CoreError::new(
                    "proposal_map_id_invalid",
                    "A proposta precisa identificar um mapa jogável com ID u32.",
                )
            })?;
        if proposal_map_id != map_id {
            return Err(CoreError::new(
                "proposal_map_mismatch",
                "O ChangeSet não aponta para o mapa declarado na proposta validada.",
            ));
        }
        let report = self.inspection_report()?;
        let map = report
            .get("maps")
            .and_then(Value::as_array)
            .and_then(|maps| {
                maps.iter()
                    .find(|map| map.get("id").and_then(Value::as_u64) == Some(u64::from(map_id)))
            })
            .ok_or_else(|| {
                CoreError::new(
                    "map_not_found",
                    "O mapa do ChangeSet não existe no projeto.",
                )
            })?;
        if map.get("node_type").and_then(Value::as_str) != Some("map") {
            return Err(CoreError::new(
                "map_not_playable",
                "O ID informado não corresponde a um mapa jogável.",
            ));
        }
        let source_file = format!("Map{map_id:04}.lmu");
        let mut matching_sources = self
            .sources
            .iter()
            .filter(|source| source.relative_path.eq_ignore_ascii_case(&source_file));
        let source = matching_sources.next().ok_or_else(|| {
            CoreError::new(
                "map_file_not_found",
                "O arquivo LMU do mapa não está autorizado nesta sessão.",
            )
        })?;
        if matching_sources.next().is_some() {
            return Err(CoreError::new(
                "map_file_ambiguous",
                "Mais de um arquivo corresponde ao ID deste mapa.",
            ));
        }
        let path = self.authorized_lcf_path(&source.relative_path)?;
        let source_lmu = fs::read(&path).map_err(|_| {
            CoreError::new(
                "file_unavailable",
                "O arquivo LMU autorizado não está acessível para preview.",
            )
        })?;
        if source_lmu.len() as u64 != source.size || sha256(&source_lmu) != source.sha256 {
            return Err(CoreError::new(
                "snapshot_inconsistent",
                "O arquivo LMU mudou durante a preparação do preview.",
            ));
        }

        let changeset_has_pages = serde_json::from_slice::<Value>(change_set_json)
            .ok()
            .and_then(|change_set| change_set.get("operations").cloned())
            .and_then(|operations| operations.as_array().cloned())
            .and_then(|operations| operations.first().cloned())
            .is_some_and(|operation| operation.get("pages").is_some());
        let record_ids = changeset_has_pages
            .then(|| self.proposal_context_index())
            .transpose()?;
        let available_switch_ids = record_ids.as_ref().map(|ids| &ids.switch_ids);
        let available_variable_ids = record_ids.as_ref().map(|ids| &ids.variable_ids);
        let preview = change_set::plan_change_set(
            change_set_json,
            &ChangeSetContext {
                project_id: &self.project_id,
                project_revision: &self.revision,
                proposal,
                map_id,
                source_file: &source.relative_path,
                effective_encoding: self.effective_encoding.as_deref(),
                effective_encoding_source: &self.encoding_source,
                encoding_evidence_sha256: self.encoding_evidence_sha256.as_deref(),
                source_lmu: &source_lmu,
                npc_candidate: npc_candidate.as_ref(),
                available_switch_ids,
                available_variable_ids,
            },
        )
        .map_err(|error| CoreError::new(error.code, error.message))?;
        self.ensure_unchanged()?;
        Ok(preview)
    }

    pub fn project_validate(&self) -> Result<Value, CoreError> {
        let report = self.inspection_report()?;
        let diagnostics = report
            .get("diagnostics")
            .cloned()
            .unwrap_or_else(|| json!([]));
        let mut lcf_files = self
            .sources
            .iter()
            .filter(|source| {
                let extension = Path::new(&source.relative_path)
                    .extension()
                    .and_then(|extension| extension.to_str());
                extension.is_some_and(|extension| {
                    matches!(
                        extension.to_ascii_lowercase().as_str(),
                        "ldb" | "lmt" | "lmu"
                    )
                })
            })
            .map(|source| source.relative_path.as_str())
            .collect::<Vec<_>>();
        lcf_files.sort_unstable();
        let mut audits = Vec::with_capacity(lcf_files.len());
        for relative_path in lcf_files {
            let path = self.authorized_lcf_path(relative_path)?;
            let audit = lcf_audit::audit_value(&path);
            audits.push(json!({
                "path": relative_path,
                "status": audit.get("status"),
                "unknown_chunks": audit.get("unknown_chunks"),
                "diagnostics": audit.get("diagnostics"),
            }));
        }
        self.ensure_unchanged()?;
        let semantic_ok = report.get("status").and_then(Value::as_str) == Some("ok")
            && diagnostics.as_array().is_some_and(Vec::is_empty);
        let audits_ok = audits.iter().all(|audit| {
            audit.get("status").and_then(Value::as_str) == Some("ok")
                && audit.get("unknown_chunks").and_then(Value::as_u64) == Some(0)
                && audit
                    .get("diagnostics")
                    .and_then(Value::as_array)
                    .is_some_and(Vec::is_empty)
        });
        self.bounded_envelope(json!({
            "status": if semantic_ok && audits_ok { "ok" } else { "review_required" },
            "semantic_status": report.get("status"),
            "diagnostics": diagnostics,
            "lcf_audits": audits,
            "write_capability": "unavailable",
        }))
    }

    pub fn proposal_context_index(&self) -> Result<ProposalContextIndex, CoreError> {
        let report = self.inspection_report()?;
        let maps = report
            .get("maps")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|map| {
                let id = map
                    .get("id")?
                    .as_u64()
                    .and_then(|id| u32::try_from(id).ok())?;
                Some((
                    id,
                    ProposalMapContext {
                        id,
                        node_type: map
                            .get("node_type")
                            .and_then(Value::as_str)
                            .unwrap_or("unknown")
                            .to_string(),
                        width: map
                            .get("width")
                            .and_then(Value::as_u64)
                            .and_then(|width| u32::try_from(width).ok()),
                        height: map
                            .get("height")
                            .and_then(Value::as_u64)
                            .and_then(|height| u32::try_from(height).ok()),
                    },
                ))
            })
            .collect();
        let record_ids = |field: &str| {
            report
                .get(field)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|item| {
                    item.get("id")
                        .and_then(Value::as_u64)
                        .and_then(|id| u32::try_from(id).ok())
                })
                .collect::<BTreeSet<_>>()
        };
        let events = report
            .get("events")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|event| {
                Some(ProposalEventContext {
                    map_id: event
                        .get("map_id")?
                        .as_u64()
                        .and_then(|id| u32::try_from(id).ok())?,
                    id: event
                        .get("id")?
                        .as_u64()
                        .and_then(|id| u32::try_from(id).ok())?,
                    x: event
                        .get("x")
                        .and_then(Value::as_i64)
                        .and_then(|x| i32::try_from(x).ok()),
                    y: event
                        .get("y")
                        .and_then(Value::as_i64)
                        .and_then(|y| i32::try_from(y).ok()),
                })
            })
            .collect();
        let asset_values = report
            .get("references")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|reference| reference.get("value")?.as_str().map(str::to_string))
            .collect();
        let diagnostics = report
            .get("diagnostics")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let lcf_files = self
            .sources
            .iter()
            .filter(|source| {
                Path::new(&source.relative_path)
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| {
                        matches!(
                            extension.to_ascii_lowercase().as_str(),
                            "ldb" | "lmt" | "lmu"
                        )
                    })
            })
            .map(|source| source.relative_path.clone())
            .collect();
        let index = ProposalContextIndex {
            status: report
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_string(),
            diagnostics,
            maps,
            actor_ids: record_ids("actors"),
            switch_ids: record_ids("switches"),
            variable_ids: record_ids("variables"),
            database_record_ids: database_record_ids(report),
            equipment_types: equipment_types(report),
            equipment_permissions: equipment_permissions(report),
            events,
            asset_values,
            lcf_files,
        };
        self.ensure_unchanged()?;
        Ok(index)
    }

    fn list_field(
        &self,
        field: &str,
        offset: usize,
        requested_limit: Option<usize>,
    ) -> Result<Value, CoreError> {
        self.list_field_with(field, offset, requested_limit, |item| item.clone())
    }

    fn list_field_with(
        &self,
        field: &str,
        offset: usize,
        requested_limit: Option<usize>,
        project_item: impl Fn(&Value) -> Value,
    ) -> Result<Value, CoreError> {
        let limit = requested_limit.unwrap_or(DEFAULT_PAGE_SIZE);
        if limit == 0 || limit > MAX_PAGE_SIZE {
            return Err(CoreError::new(
                "invalid_page_size",
                "O limite deve estar entre 1 e 100 itens.",
            ));
        }
        let report = self.inspection_report()?;
        let items = report.get(field).and_then(Value::as_array).ok_or_else(|| {
            CoreError::new("inspection_unavailable", "A lista não está disponível.")
        })?;
        let page = items
            .iter()
            .skip(offset)
            .take(limit)
            .map(project_item)
            .collect::<Vec<_>>();
        self.bounded_envelope(json!({
            "items": page,
            "pagination": {
                "offset": offset,
                "limit": limit,
                "total": items.len(),
                "has_more": offset.saturating_add(limit) < items.len(),
            }
        }))
    }

    fn inspection_report(&self) -> Result<&Value, CoreError> {
        self.inspection_snapshot().map(|snapshot| &snapshot.report)
    }

    fn inspection_snapshot(&self) -> Result<&inspect::InspectionSnapshot, CoreError> {
        self.ensure_unchanged()?;
        if self.inspection.get().is_none() {
            let before = source_manifest(&self.root)?;
            if revision_hash(&before) != self.revision {
                return Err(CoreError::new(
                    "snapshot_inconsistent",
                    "Os arquivos do projeto mudaram desde a autorização da sessão; reinicie a sessão MCP.",
                ));
            }
            let report = inspect::inspect_snapshot_with_encoding(
                &self.root,
                self.effective_encoding.as_deref(),
            );
            let after = source_manifest(&self.root)?;
            if revision_hash(&after) != self.revision {
                return Err(CoreError::new(
                    "snapshot_inconsistent",
                    "O projeto mudou durante a inspeção; os dados não foram publicados.",
                ));
            }
            let _ = self.inspection.set(report);
        }
        self.inspection.get().ok_or_else(|| {
            CoreError::new(
                "inspection_unavailable",
                "A inspeção do projeto não está disponível.",
            )
        })
    }

    fn ensure_unchanged(&self) -> Result<(), CoreError> {
        let current = source_manifest(&self.root)?;
        if revision_hash(&current) == self.revision {
            Ok(())
        } else {
            Err(CoreError::new(
                "snapshot_inconsistent",
                "Os arquivos do projeto mudaram; reinicie a sessão para autorizar a nova revisão.",
            ))
        }
    }

    fn authorized_lcf_path(&self, relative: &str) -> Result<PathBuf, CoreError> {
        let input = Path::new(relative);
        if input.as_os_str().is_empty()
            || input
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
            || input.components().count() != 1
        {
            return Err(CoreError::new(
                "path_outside_project",
                "Informe somente um nome de arquivo LCF da raiz do projeto.",
            ));
        }
        let Some(source) = self.sources.iter().find(|source| {
            source.relative_path == relative
                && Path::new(&source.relative_path)
                    .extension()
                    .and_then(|value| value.to_str())
                    .is_some_and(|extension| {
                        matches!(
                            extension.to_ascii_lowercase().as_str(),
                            "ldb" | "lmt" | "lmu"
                        )
                    })
        }) else {
            return Err(CoreError::new(
                "file_not_authorized",
                "O arquivo não pertence à lista LCF autorizada para esta sessão.",
            ));
        };
        let _ = source;
        let path = self.root.join(relative);
        let canonical = fs::canonicalize(&path).map_err(|_| {
            CoreError::new(
                "file_unavailable",
                "O arquivo LCF autorizado não está acessível.",
            )
        })?;
        if !canonical.starts_with(&self.root) || canonical != path {
            return Err(CoreError::new(
                "path_outside_project",
                "O arquivo LCF não é um arquivo regular dentro do projeto autorizado.",
            ));
        }
        Ok(canonical)
    }

    fn envelope(&self, data: Value) -> Value {
        json!({
            "contract_version": CONTRACT_VERSION,
            "project_id": self.project_id,
            "project_revision": self.revision,
            "revision_scope": "lcf_ini_runtime_inputs",
            "snapshot_consistent": true,
            "data": data,
        })
    }

    fn bounded_envelope(&self, data: Value) -> Result<Value, CoreError> {
        let value = self.envelope(data);
        let size = serde_json::to_vec(&value).map_or(usize::MAX, |encoded| encoded.len());
        if size <= MAX_RESPONSE_BYTES {
            return Ok(value);
        }
        Err(CoreError::new(
            "response_too_large",
            "A resposta excede 256 KiB; use uma lista paginada ou consulte um item menor.",
        ))
    }
}

fn database_record_ids(report: &Value) -> BTreeMap<String, BTreeSet<u32>> {
    let mut ids = BTreeMap::new();
    for (category, field) in [
        ("classes", "classes"),
        ("skills", "skills"),
        ("items", "items"),
        ("enemies", "enemies"),
        ("troops", "troops"),
        ("states", "states"),
        ("animations", "animations"),
        ("battler_animations", "battler_animations"),
    ] {
        let values = report
            .get(field)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|item| item.get("id").and_then(Value::as_u64))
            .filter_map(|id| u32::try_from(id).ok())
            .collect::<BTreeSet<_>>();
        ids.insert(category.to_owned(), values);
    }
    let equipment = report
        .get("items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|item| {
            item.get("item_type")
                .and_then(Value::as_i64)
                .is_some_and(|item_type| (1..=5).contains(&item_type))
        })
        .filter_map(|item| item.get("id").and_then(Value::as_u64))
        .filter_map(|id| u32::try_from(id).ok())
        .collect();
    ids.insert("equipment".to_owned(), equipment);
    ids
}

fn equipment_types(report: &Value) -> BTreeMap<u32, u32> {
    report
        .get("items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let id = item
                .get("id")?
                .as_u64()
                .and_then(|id| u32::try_from(id).ok())?;
            let item_type = item
                .get("item_type")?
                .as_u64()
                .and_then(|item_type| u32::try_from(item_type).ok())?;
            (1..=5).contains(&item_type).then_some((id, item_type))
        })
        .collect()
}

fn equipment_permissions(report: &Value) -> BTreeMap<u32, EquipmentPermissions> {
    report
        .get("items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let id = item
                .get("id")?
                .as_u64()
                .and_then(|id| u32::try_from(id).ok())?;
            let item_type = item.get("item_type")?.as_i64()?;
            if !(1..=5).contains(&item_type) {
                return None;
            }
            let parse_bits = |key: &str| {
                item.get(key)
                    .and_then(Value::as_array)
                    .and_then(|bits| bits.iter().map(Value::as_bool).collect::<Option<Vec<_>>>())
            };
            Some((
                id,
                EquipmentPermissions {
                    actors: parse_bits("actor_set"),
                    classes: parse_bits("class_set"),
                },
            ))
        })
        .collect()
}

fn validate_skill_creation_context(
    new_skill_id: u32,
    skill_type: u32,
    switch_id: u32,
    animation_id: u32,
    battler_animation_id: Option<u32>,
    context: &ProposalContextIndex,
) -> Result<(), CoreError> {
    let next_skill_id = context
        .database_record_ids
        .get("skills")
        .and_then(|ids| ids.iter().next_back().copied())
        .unwrap_or(0)
        .checked_add(1);
    if context
        .database_record_ids
        .get("skills")
        .is_some_and(|ids| ids.contains(&new_skill_id))
    {
        return Err(CoreError::new(
            "skill_id_unavailable",
            format!("O ID de habilidade {new_skill_id} já está ocupado no snapshot autorizado."),
        ));
    }
    if next_skill_id != Some(new_skill_id) {
        return Err(CoreError::new(
            "skill_id_not_next",
            "Uma nova habilidade deve usar o próximo ID sequencial disponível no snapshot.",
        ));
    }
    if !context
        .database_record_ids
        .get("animations")
        .is_some_and(|ids| ids.contains(&animation_id))
    {
        return Err(CoreError::new(
            "skill_animation_not_found",
            format!("A animação de batalha {animation_id} não existe no snapshot autorizado."),
        ));
    }
    if let Some(battler_animation_id) = battler_animation_id
        && !context
            .database_record_ids
            .get("battler_animations")
            .is_some_and(|ids| ids.contains(&battler_animation_id))
    {
        return Err(CoreError::new(
            "skill_battler_animation_not_found",
            format!(
                "A animação de battler {battler_animation_id} não existe no snapshot autorizado."
            ),
        ));
    }
    if skill_type == 3 && !context.switch_ids.contains(&switch_id) {
        return Err(CoreError::new(
            "skill_switch_not_found",
            format!("O switch {switch_id} não existe no snapshot autorizado."),
        ));
    }
    Ok(())
}

fn validate_actor_equipment_compatibility(
    actor_id: u32,
    class_id: Option<u32>,
    equipment: crate::lcf_lossless::ActorInitialEquipment,
    context: &ProposalContextIndex,
) -> Result<(), CoreError> {
    let slots = [
        ("weapon_id", equipment.weapon_id, 1),
        ("shield_id", equipment.shield_id, 2),
        ("armor_id", equipment.armor_id, 3),
        ("helmet_id", equipment.helmet_id, 4),
        ("accessory_id", equipment.accessory_id, 5),
    ];
    for (slot, item_id, expected_type) in slots {
        let Some(item_id) = item_id else {
            continue;
        };
        if context.equipment_types.get(&item_id) != Some(&expected_type) {
            return Err(CoreError::new(
                "actor_equipment_slot_mismatch",
                format!(
                    "O equipamento {item_id} não corresponde ao slot {slot} no snapshot atual."
                ),
            ));
        }
        let permissions = context.equipment_permissions.get(&item_id).ok_or_else(|| {
            CoreError::new(
                "actor_equipment_permissions_unknown",
                format!("As permissões do equipamento {item_id} não puderam ser lidas."),
            )
        })?;
        let actor_index = usize::try_from(actor_id.saturating_sub(1)).unwrap_or(usize::MAX);
        if permissions
            .actors
            .as_ref()
            .and_then(|bits| bits.get(actor_index))
            != Some(&true)
        {
            return Err(CoreError::new(
                "actor_equipment_actor_incompatible",
                format!("O equipamento {item_id} não declara permissão para o ator {actor_id}."),
            ));
        }
        if let Some(class_id) = class_id {
            let class_index = usize::try_from(class_id.saturating_sub(1)).unwrap_or(usize::MAX);
            if permissions
                .classes
                .as_ref()
                .and_then(|bits| bits.get(class_index))
                != Some(&true)
            {
                return Err(CoreError::new(
                    "actor_equipment_class_incompatible",
                    format!(
                        "O equipamento {item_id} não declara permissão para a classe {class_id}."
                    ),
                ));
            }
        }
    }
    Ok(())
}

fn state_reference_status(mention_count: usize, scan_complete: bool) -> &'static str {
    if mention_count > 0 {
        "possible_reference_found"
    } else if scan_complete {
        "no_references_found_in_complete_scan"
    } else {
        "unknown_incomplete_scan"
    }
}

fn actor_summary(actor: &Value) -> Value {
    let mut summary = serde_json::Map::new();
    for field in [
        "id",
        "name",
        "title",
        "class_id",
        "initial_level",
        "final_level",
        "character",
        "character_index",
        "face",
        "face_index",
        "initial_equipment",
        "battle_x",
        "battle_y",
        "battler_animation_id",
    ] {
        if let Some(value) = actor.get(field) {
            summary.insert(field.to_owned(), value.clone());
        }
    }
    if let Some(skills) = actor.get("skills").and_then(Value::as_array) {
        summary.insert("skill_count".to_owned(), json!(skills.len()));
    }
    Value::Object(summary)
}

fn database_category_field(category: &str) -> Result<(&'static str, bool), CoreError> {
    match category {
        "classes" => Ok(("classes", false)),
        "skills" => Ok(("skills", false)),
        "equipment" => Ok(("items", true)),
        "items" => Ok(("items", false)),
        "enemies" => Ok(("enemies", false)),
        "troops" => Ok(("troops", false)),
        "states" => Ok(("states", false)),
        "animations" => Ok(("animations", false)),
        "battler_animations" => Ok(("battler_animations", false)),
        _ => Err(CoreError::new(
            "unsupported_database_category",
            "A categoria deve ser classes, skills, equipment, items, enemies, troops, states, animations ou battler_animations.",
        )),
    }
}

fn record_exists_in(report: &Value, collection: &str, id: u32) -> bool {
    report
        .get(collection)
        .and_then(Value::as_array)
        .is_some_and(|items| {
            items
                .iter()
                .any(|item| item.get("id").and_then(Value::as_u64) == Some(u64::from(id)))
        })
}

fn event_occupies_position_in(report: &Value, map_id: u32, x: u32, y: u32) -> bool {
    report
        .get("events")
        .and_then(Value::as_array)
        .is_some_and(|events| {
            events.iter().any(|event| {
                event.get("map_id").and_then(Value::as_u64) == Some(u64::from(map_id))
                    && event.get("x").and_then(Value::as_u64) == Some(u64::from(x))
                    && event.get("y").and_then(Value::as_u64) == Some(u64::from(y))
            })
        })
}

fn asset_reference_exists_in(report: &Value, value: &str) -> bool {
    report
        .get("references")
        .and_then(Value::as_array)
        .is_some_and(|references| {
            references
                .iter()
                .any(|reference| reference.get("value").and_then(Value::as_str) == Some(value))
        })
}

fn character_asset_reference_exists_in(report: &Value, value: &str) -> bool {
    report
        .get("references")
        .and_then(Value::as_array)
        .is_some_and(|references| {
            references.iter().any(|reference| {
                reference.get("field").and_then(Value::as_str) == Some("character_name")
                    && reference.get("value").and_then(Value::as_str) == Some(value)
            })
        })
}

fn find_by_id<'a>(report: &'a Value, field: &str, id: u32) -> Result<&'a Value, CoreError> {
    report
        .get(field)
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|item| item.get("id").and_then(Value::as_u64) == Some(u64::from(id)))
        })
        .ok_or_else(|| CoreError::new("item_not_found", "O registro solicitado não existe."))
}

fn source_manifest(root: &Path) -> Result<Vec<SourceFile>, CoreError> {
    let entries = fs::read_dir(root).map_err(|_| {
        CoreError::new(
            "project_unreadable",
            "Não foi possível listar o projeto autorizado.",
        )
    })?;
    let mut selected = BTreeMap::<String, PathBuf>::new();
    for entry in entries {
        let entry = entry.map_err(|_| {
            CoreError::new(
                "project_unreadable",
                "Uma entrada do projeto não pôde ser lida.",
            )
        })?;
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_ascii_lowercase();
        let is_input = matches!(
            lower.as_str(),
            "rpg_rt.ldb" | "rpg_rt.lmt" | "rpg_rt.ini" | "rpg_rt.exe"
        ) || (lower.starts_with("map") && lower.ends_with(".lmu"));
        if !is_input {
            continue;
        }
        let file_type = entry.file_type().map_err(|_| {
            CoreError::new(
                "project_unreadable",
                "Um arquivo de entrada não pôde ser inspecionado.",
            )
        })?;
        if file_type.is_symlink() {
            return Err(CoreError::new(
                "symlink_not_allowed",
                "Arquivos de entrada LCF não podem ser links simbólicos.",
            ));
        }
        if !file_type.is_file() {
            continue;
        }
        if selected.insert(lower, entry.path()).is_some() {
            return Err(CoreError::new(
                "ambiguous_project_file",
                "Há nomes de arquivos de entrada duplicados sem distinção entre maiúsculas e minúsculas.",
            ));
        }
    }
    if !selected.contains_key("rpg_rt.ldb") || !selected.contains_key("rpg_rt.lmt") {
        return Err(CoreError::new(
            "project_files_missing",
            "O projeto autorizado precisa conter RPG_RT.ldb e RPG_RT.lmt.",
        ));
    }
    if selected.len() > MAX_SOURCE_FILES {
        return Err(CoreError::new(
            "project_too_large",
            "O projeto contém arquivos LCF demais para uma sessão de leitura.",
        ));
    }

    let mut total = 0_u64;
    let mut sources = Vec::with_capacity(selected.len());
    for (lower, path) in selected {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let canonical = fs::canonicalize(&path).map_err(|_| {
            CoreError::new(
                "source_unavailable",
                "Um arquivo de entrada do projeto está indisponível.",
            )
        })?;
        if canonical.parent() != Some(root) || canonical != path {
            return Err(CoreError::new(
                "path_outside_project",
                "Um arquivo de entrada resolve para fora da pasta autorizada.",
            ));
        }
        let before = fs::metadata(&canonical).map_err(|_| {
            CoreError::new(
                "source_unavailable",
                "Um arquivo de entrada do projeto está indisponível.",
            )
        })?;
        if before.len() > MAX_SOURCE_FILE_BYTES {
            return Err(CoreError::new(
                "source_too_large",
                "Um arquivo de entrada excede o limite de 256 MiB.",
            ));
        }
        total = total.saturating_add(before.len());
        if total > MAX_SOURCE_TOTAL_BYTES {
            return Err(CoreError::new(
                "project_too_large",
                "Os arquivos de entrada excedem o limite agregado de 1 GiB.",
            ));
        }
        let mut reader = BufReader::new(File::open(&canonical).map_err(|_| {
            CoreError::new(
                "source_unavailable",
                "Um arquivo de entrada do projeto não pôde ser aberto.",
            )
        })?);
        let mut hasher = Sha256::new();
        let mut buffer = [0_u8; 64 * 1024];
        let mut read_bytes = 0_u64;
        loop {
            let count = reader.read(&mut buffer).map_err(|_| {
                CoreError::new(
                    "source_unavailable",
                    "Um arquivo de entrada não pôde ser lido.",
                )
            })?;
            if count == 0 {
                break;
            }
            hasher.update(&buffer[..count]);
            read_bytes = read_bytes.saturating_add(count as u64);
        }
        let after = fs::metadata(&canonical).map_err(|_| {
            CoreError::new(
                "snapshot_inconsistent",
                "Um arquivo mudou enquanto era identificado.",
            )
        })?;
        if read_bytes != before.len()
            || after.len() != before.len()
            || after.modified().ok() != before.modified().ok()
        {
            return Err(CoreError::new(
                "snapshot_inconsistent",
                "Um arquivo mudou durante a identificação da revisão do projeto.",
            ));
        }
        sources.push(SourceFile {
            relative_path: name,
            size: before.len(),
            sha256: hex(&hasher.finalize()),
        });
        let _ = lower;
    }
    sources.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
    Ok(sources)
}

fn revision_hash(files: &[SourceFile]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"sgd-maker-project-revision-v1\0");
    for file in files {
        hasher.update(file.relative_path.as_bytes());
        hasher.update([0]);
        hasher.update(file.size.to_le_bytes());
        hasher.update([0]);
        hasher.update(file.sha256.as_bytes());
        hasher.update([0]);
    }
    format!("sha256:{}", hex(&hasher.finalize()))
}

fn project_encoding_from_ini(root: &Path) -> Option<String> {
    let bytes = fs::read(root.join("RPG_RT.ini")).ok()?;
    let contents =
        std::str::from_utf8(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes)).ok()?;
    let mut section = String::new();
    let mut declarations = BTreeSet::new();
    for line in contents.lines() {
        let line = line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_ascii_lowercase();
            continue;
        }
        if !matches!(section.as_str(), "easy rpg" | "easyrpg" | "rpg_rt") {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if !key.trim().eq_ignore_ascii_case("encoding") {
            continue;
        }
        let value = value.trim().trim_matches(['"', '\'']);
        let label = match value.to_ascii_lowercase().as_str() {
            "65001" => "utf-8",
            "932" => "windows-31j",
            "936" => "gbk",
            "949" => "euc-kr",
            "950" => "big5",
            "874" => "windows-874",
            "1250" => "windows-1250",
            "1251" => "windows-1251",
            "1252" => "windows-1252",
            "1253" => "windows-1253",
            "1254" => "windows-1254",
            "1255" => "windows-1255",
            "1256" => "windows-1256",
            "1257" => "windows-1257",
            "1258" => "windows-1258",
            _ => value,
        };
        let canonical = encoding_rs::Encoding::for_label(label.as_bytes())
            .map(|encoding| encoding.name().to_owned())
            .unwrap_or_else(|| format!("unsupported:{value}"));
        declarations.insert(canonical);
    }
    match declarations.len() {
        0 => None,
        1 => declarations.into_iter().next(),
        _ => Some("ambiguous".to_owned()),
    }
}

fn resolve_project_encoding(
    declared: Option<String>,
    evidence: Option<&ProjectEncodingEvidence>,
    project_id: &str,
    project_revision: &str,
) -> (Option<String>, String, Option<String>) {
    let Some(evidence) = evidence else {
        let source = if declared.is_some() {
            "rpg_rt_ini"
        } else {
            "unverified"
        };
        return (declared, source.to_owned(), None);
    };
    if !evidence.matches(project_id, project_revision) || evidence.validate().is_err() {
        let source = if declared.is_some() {
            "rpg_rt_ini"
        } else {
            "unverified"
        };
        return (declared, source.to_owned(), None);
    }
    let encoding = encoding_rs::Encoding::for_label(evidence.encoding.trim().as_bytes())
        .map(|value| value.name().to_owned());
    match (declared, encoding) {
        (Some(declared), Some(proven)) if declared.eq_ignore_ascii_case(&proven) => (
            Some(declared),
            "rpg_rt_ini".to_owned(),
            Some(evidence.evidence_sha256()),
        ),
        (Some(declared), Some(_proven))
            if declared == "ambiguous" || declared.starts_with("unsupported:") =>
        {
            (
                Some(declared),
                "rpg_rt_ini_invalid".to_owned(),
                Some(evidence.evidence_sha256()),
            )
        }
        (Some(_), Some(_)) => (
            Some("ambiguous".to_owned()),
            "conflicting_evidence".to_owned(),
            Some(evidence.evidence_sha256()),
        ),
        (Some(declared), None) => (Some(declared), "rpg_rt_ini".to_owned(), None),
        (None, Some(proven)) => (
            Some(proven),
            "editor_runtime_evidence".to_owned(),
            Some(evidence.evidence_sha256()),
        ),
        (None, None) => (None, "unverified".to_owned(), None),
    }
}

fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn is_map_filename(filename: &str) -> bool {
    let bytes = filename.as_bytes();
    bytes.len() == 11
        && &bytes[..3] == b"Map"
        && bytes[3..7].iter().all(u8::is_ascii_digit)
        && &bytes[7..] == b".lmu"
}

fn is_authorized_revision_filename(filename: &str) -> bool {
    filename == "RPG_RT.ldb" || is_map_filename(filename)
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(output, "{byte:02x}");
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc_authoring::{NpcCandidateRequest, NpcLayer};
    use crate::passability::{MapPassabilityQuery, Position, QueryMode, RuntimeState};
    use std::process::Command;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn collect_incomplete_edge_causes(result: &Value) -> std::collections::BTreeSet<String> {
        let details = &result["details"];
        let mut causes = std::collections::BTreeSet::new();
        for value in [
            &result["reason"]["code"],
            &details["reason"],
            &details["source"]["reason"],
            &details["destination"]["reason"],
        ] {
            if let Some(cause) = value.as_str() {
                causes.insert(cause.to_owned());
            }
        }

        let event_collision = &details["event_collision"];
        if event_collision["status"].as_str() == Some("UNKNOWN") {
            if let Some(cause) = event_collision["reason"].as_str() {
                causes.insert(cause.to_owned());
            }
            if let Some(diagnostics) = event_collision["diagnostics"].as_array() {
                for diagnostic in diagnostics {
                    if let Some(cause) = diagnostic["reason"].as_str() {
                        causes.insert(cause.to_owned());
                    }
                }
            }
        }
        causes
    }

    #[test]
    fn incomplete_edge_cause_inventory_reads_nested_event_and_terrain_reasons() {
        let result = json!({
            "reason": null,
            "details": {
                "reason": "terrain_data_incomplete",
                "source": { "reason": "event_tile_override_unmodeled" },
                "event_collision": {
                    "status": "UNKNOWN",
                    "diagnostics": [{
                        "status": "UNKNOWN",
                        "reason": "variable_100_state_unknown"
                    }]
                }
            }
        });

        assert_eq!(
            collect_incomplete_edge_causes(&result),
            std::collections::BTreeSet::from([
                "event_tile_override_unmodeled".to_owned(),
                "terrain_data_incomplete".to_owned(),
                "variable_100_state_unknown".to_owned(),
            ])
        );
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("time")
                .as_nanos();
            let path = std::env::temp_dir().join(format!("sgd-maker-core-{unique}"));
            fs::create_dir(&path).expect("create temp dir");
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn fixture() -> TempDir {
        let temp = TempDir::new();
        fs::write(temp.0.join("RPG_RT.ldb"), b"db").unwrap();
        fs::write(temp.0.join("RPG_RT.lmt"), b"lmt").unwrap();
        fs::write(temp.0.join("RPG_RT.ini"), b"[RPG_RT]\nGameTitle=Test\n").unwrap();
        fs::write(temp.0.join("Map0001.lmu"), b"map").unwrap();
        temp
    }

    #[test]
    fn actor_summary_keeps_identity_and_omits_large_detail_arrays() {
        let actor = json!({
            "id": 7,
            "name": "Rin",
            "class_id": 3,
            "initial_level": 1,
            "final_level": 50,
            "initial_equipment": {"weapon_id": 2},
            "battle_x": 260,
            "battle_y": 120,
            "battler_animation_id": 3,
            "parameters": {"max_hp": [100, 200]},
            "skills": [{"id": 1}, {"id": 2}],
        });

        let summary = actor_summary(&actor);

        assert_eq!(summary["id"], 7);
        assert_eq!(summary["name"], "Rin");
        assert_eq!(summary["battle_x"], 260);
        assert_eq!(summary["battle_y"], 120);
        assert_eq!(summary["battler_animation_id"], 3);
        assert_eq!(summary["skill_count"], 2);
        assert!(summary.get("parameters").is_none());
        assert!(summary.get("skills").is_none());
    }

    #[test]
    fn equipment_permission_context_keeps_actor_and_class_bitsets() {
        let report = json!({
            "items": [
                {
                    "id": 4,
                    "item_type": 1,
                    "actor_set": [true, false],
                    "class_set": [false, true]
                },
                {"id": 5, "item_type": 6, "actor_set": [true]}
            ]
        });

        let permissions = equipment_permissions(&report);

        assert_eq!(permissions.len(), 1);
        assert_eq!(
            permissions.get(&4),
            Some(&EquipmentPermissions {
                actors: Some(vec![true, false]),
                classes: Some(vec![false, true]),
            })
        );
    }

    #[test]
    fn actor_creation_rejects_equipment_not_allowed_for_actor_or_class() {
        use crate::lcf_lossless::ActorInitialEquipment;

        let context = |equipment_types, equipment_permissions| ProposalContextIndex {
            status: "ok".to_owned(),
            diagnostics: Vec::new(),
            maps: BTreeMap::new(),
            actor_ids: BTreeSet::new(),
            switch_ids: BTreeSet::new(),
            variable_ids: BTreeSet::new(),
            database_record_ids: BTreeMap::new(),
            equipment_types,
            equipment_permissions,
            events: Vec::new(),
            asset_values: BTreeSet::new(),
            lcf_files: BTreeSet::new(),
        };

        let equipment = ActorInitialEquipment {
            weapon_id: Some(17),
            shield_id: Some(44),
            armor_id: Some(55),
            helmet_id: Some(70),
            accessory_id: None,
        };
        let types = BTreeMap::from([(17, 1), (44, 2), (55, 3), (70, 4)]);
        let allowed = BTreeMap::from([
            (
                17,
                EquipmentPermissions {
                    actors: Some(vec![true, true]),
                    classes: Some(vec![true; 17]),
                },
            ),
            (
                44,
                EquipmentPermissions {
                    actors: Some(vec![true, false]),
                    classes: Some(vec![true; 17]),
                },
            ),
            (
                55,
                EquipmentPermissions {
                    actors: Some(vec![true, true]),
                    classes: Some(vec![true; 17]),
                },
            ),
            (
                70,
                EquipmentPermissions {
                    actors: Some(vec![true, true]),
                    classes: Some(vec![true; 17]),
                },
            ),
        ]);

        let error = validate_actor_equipment_compatibility(
            2,
            Some(17),
            equipment,
            &context(types.clone(), allowed.clone()),
        )
        .unwrap_err();
        assert_eq!(error.code, "actor_equipment_actor_incompatible");

        let allowed_for_actor = allowed
            .into_iter()
            .map(|(id, mut permissions)| {
                if id == 44 {
                    permissions.actors = Some(vec![true, true]);
                    permissions.classes = Some(vec![true; 16]);
                }
                (id, permissions)
            })
            .collect();
        let error = validate_actor_equipment_compatibility(
            2,
            Some(17),
            equipment,
            &context(types.clone(), allowed_for_actor),
        )
        .unwrap_err();
        assert_eq!(error.code, "actor_equipment_class_incompatible");

        let fully_allowed = BTreeMap::from([
            (
                17,
                EquipmentPermissions {
                    actors: Some(vec![true, true]),
                    classes: Some(vec![true; 17]),
                },
            ),
            (
                44,
                EquipmentPermissions {
                    actors: Some(vec![true, true]),
                    classes: Some(vec![true; 17]),
                },
            ),
            (
                55,
                EquipmentPermissions {
                    actors: Some(vec![true, true]),
                    classes: Some(vec![true; 17]),
                },
            ),
            (
                70,
                EquipmentPermissions {
                    actors: Some(vec![true, true]),
                    classes: Some(vec![true; 17]),
                },
            ),
        ]);
        validate_actor_equipment_compatibility(
            2,
            Some(17),
            equipment,
            &context(types.clone(), fully_allowed.clone()),
        )
        .unwrap();

        let error = validate_actor_equipment_compatibility(
            2,
            Some(17),
            equipment,
            &context(
                BTreeMap::from([(17, 1), (44, 1), (55, 3), (70, 4)]),
                fully_allowed,
            ),
        )
        .unwrap_err();
        assert_eq!(error.code, "actor_equipment_slot_mismatch");

        let error = validate_actor_equipment_compatibility(
            2,
            Some(17),
            equipment,
            &context(types, BTreeMap::new()),
        )
        .unwrap_err();
        assert_eq!(error.code, "actor_equipment_permissions_unknown");
    }

    #[test]
    fn database_catalogs_are_typed_paginated_and_equipment_is_a_filtered_item_view() {
        let temp = fixture();
        let project = ProjectSession::open(&temp.0).unwrap();
        project
            .inspection
            .set(inspect::InspectionSnapshot {
                report: json!({
                    "status": "ok",
                    "diagnostics": [],
                    "classes": [{"id": 1, "name": "Explorador", "skill_count": 2}],
                    "skills": [{"id": 3, "name": "Primeiros socorros", "sp_cost": 2}],
                    "items": [
                        {"id": 1, "name": "Pocao", "item_type": 0},
                        {"id": 2, "name": "Espada", "item_type": 1},
                        {"id": 3, "name": "Escudo", "item_type": 2},
                        {"id": 4, "name": "Item estranho", "item_type": 11}
                    ],
                    "enemies": [{"id": 1, "name": "Slime", "action_count": 1}],
                    "troops": [{"id": 1, "name": "Grupo 1", "member_count": 2}],
                    "states": [{"id": 1, "name": "Morte", "priority": 100}],
                    "animations": [{"id": 1, "name": "Cura", "frame_count": 2}],
                    "battler_animations": [{"id": 2, "name": "Hero classic", "pose_count": 2}]
                }),
                passability: Default::default(),
                switch_usage_scan: Default::default(),
                variable_usage_scan: Default::default(),
                battler_animation_poses: BTreeMap::from([(
                    2,
                    vec![
                        inspect::BattlerAnimationPoseInfo {
                            id: Some(1),
                            name: Some("Idle".to_owned()),
                            battler_name: Some("Woman1 B".to_owned()),
                        },
                        inspect::BattlerAnimationPoseInfo {
                            id: Some(2),
                            name: Some("Attack".to_owned()),
                            battler_name: None,
                        },
                    ],
                )]),
            })
            .unwrap();

        let page = project
            .database_catalog_list("equipment", 1, Some(1))
            .unwrap();
        assert_eq!(page["data"]["items"][0]["id"], 3);
        assert_eq!(page["data"]["pagination"]["total"], 2);
        assert_eq!(page["data"]["pagination"]["has_more"], false);
        assert_eq!(
            project.database_record_read("classes", 1).unwrap()["data"]["record"]["name"],
            "Explorador"
        );
        assert_eq!(
            project
                .database_catalog_list("battler_animations", 0, Some(10))
                .unwrap()["data"]["items"][0]["name"],
            "Hero classic"
        );
        assert!(
            project
                .database_catalog_list("battler_animations", 0, Some(10))
                .unwrap()["data"]["items"][0]
                .get("poses")
                .is_none()
        );
        assert_eq!(
            project
                .database_record_read("battler_animations", 2)
                .unwrap()["data"]["record"]["pose_count"],
            2
        );
        let animation = project
            .database_record_read("battler_animations", 2)
            .unwrap();
        assert_eq!(animation["data"]["record"]["poses"][0]["id"], 1);
        assert_eq!(animation["data"]["record"]["poses"][0]["name"], "Idle");
        assert_eq!(
            animation["data"]["record"]["poses"][0]["battler_name"],
            "Woman1 B"
        );
        assert!(animation["data"]["record"]["poses"][1]["battler_name"].is_null());
        assert!(
            project
                .proposal_context_index()
                .unwrap()
                .database_record_ids["battler_animations"]
                .contains(&2)
        );
        assert_eq!(
            project
                .database_record_read("equipment", 1)
                .unwrap_err()
                .code,
            "item_not_found"
        );
        assert_eq!(
            project
                .database_catalog_list("invalid", 0, None)
                .unwrap_err()
                .code,
            "unsupported_database_category"
        );
        assert_eq!(
            project
                .database_catalog_list("items", 0, Some(101))
                .unwrap_err()
                .code,
            "invalid_page_size"
        );
    }

    #[test]
    fn variable_usage_never_claims_no_references_when_lcf_audit_is_incomplete() {
        let temp = fixture();
        let project = ProjectSession::open(&temp.0).unwrap();
        let scan = inspect::StateUsageScan {
            parse_complete: true,
            scanned_sources: BTreeSet::from(["RPG_RT.ldb".to_owned(), "Map0001.lmu".to_owned()]),
            ..Default::default()
        };
        project
            .inspection
            .set(inspect::InspectionSnapshot {
                report: json!({
                    "status": "ok",
                    "diagnostics": [],
                    "variables": [{"id": 1, "name": "QA"}]
                }),
                passability: Default::default(),
                switch_usage_scan: Default::default(),
                variable_usage_scan: scan,
                battler_animation_poses: BTreeMap::new(),
            })
            .unwrap();

        let usage = project.variable_usage(Some(1), 0, None).unwrap();

        assert_eq!(usage["data"]["scan"]["complete"], false);
        assert_eq!(usage["data"]["reference_status"], "unknown_incomplete_scan");
        assert_eq!(usage["data"]["reference_count"], 0);
        assert_eq!(
            project.variable_usage(None, 0, Some(0)).unwrap_err().code,
            "invalid_page_size"
        );
        assert_eq!(
            project.variable_usage(None, 0, Some(101)).unwrap_err().code,
            "invalid_page_size"
        );
        assert_eq!(
            project.variable_usage(Some(0), 0, None).unwrap_err().code,
            "invalid_variable_id"
        );
    }

    #[test]
    fn switch_usage_never_claims_no_references_when_lcf_audit_is_incomplete() {
        let temp = fixture();
        let project = ProjectSession::open(&temp.0).unwrap();
        let scan = inspect::StateUsageScan {
            parse_complete: true,
            scanned_sources: BTreeSet::from(["RPG_RT.ldb".to_owned(), "Map0001.lmu".to_owned()]),
            ..Default::default()
        };
        project
            .inspection
            .set(inspect::InspectionSnapshot {
                report: json!({
                    "status": "ok",
                    "diagnostics": [],
                    "switches": [{"id": 5, "name": "QA"}]
                }),
                passability: Default::default(),
                switch_usage_scan: scan,
                variable_usage_scan: Default::default(),
                battler_animation_poses: BTreeMap::new(),
            })
            .unwrap();

        let usage = project.switch_usage(Some(5), 0, None).unwrap();

        assert_eq!(usage["data"]["scan"]["complete"], false);
        assert_eq!(usage["data"]["reference_status"], "unknown_incomplete_scan");
        assert_eq!(usage["data"]["reference_count"], 0);
        assert_eq!(usage["data"]["switch"]["id"], 5);
        assert_eq!(
            project.switch_usage(None, 0, Some(0)).unwrap_err().code,
            "invalid_page_size"
        );
        assert_eq!(
            project.switch_usage(Some(0), 0, None).unwrap_err().code,
            "invalid_switch_id"
        );
        assert_eq!(
            project.switch_usage(Some(6), 0, None).unwrap_err().code,
            "item_not_found"
        );
    }

    #[test]
    fn semantic_reference_helpers_require_exact_existing_records() {
        let report = json!({
            "actors": [{ "id": 3 }],
            "switches": [{ "id": 8 }],
            "variables": [{ "id": 9 }],
            "events": [{ "map_id": 2, "id": 4, "x": 5, "y": 6 }],
            "references": [{ "value": "Hero1", "source": "RPG_RT.ldb" }],
        });

        assert!(record_exists_in(&report, "actors", 3));
        assert!(record_exists_in(&report, "switches", 8));
        assert!(record_exists_in(&report, "variables", 9));
        assert!(!record_exists_in(&report, "actors", 4));
        assert!(event_occupies_position_in(&report, 2, 5, 6));
        assert!(!event_occupies_position_in(&report, 1, 5, 6));
        assert!(!event_occupies_position_in(&report, 2, 5, 7));
        assert!(asset_reference_exists_in(&report, "Hero1"));
        assert!(character_asset_reference_exists_in(
            &json!({"references": [
                {"value": "Hero1", "field": "character_name"},
                {"value": "Theme", "field": "music_name"}
            ]}),
            "Hero1"
        ));
        assert!(!character_asset_reference_exists_in(
            &json!({"references": [
                {"value": "Hero1", "field": "character_name"},
                {"value": "Theme", "field": "music_name"}
            ]}),
            "Theme"
        ));
        assert!(!asset_reference_exists_in(&report, "missing.png"));
    }

    #[test]
    fn project_revision_detects_same_size_content_changes() {
        let temp = fixture();
        let session = ProjectSession::open(&temp.0).unwrap();
        let revision = session.project_revision().to_string();
        fs::write(temp.0.join("Map0001.lmu"), b"new").unwrap();
        assert_eq!(
            session.ensure_unchanged().unwrap_err().code,
            "snapshot_inconsistent"
        );
        assert_ne!(revision, revision_hash(&source_manifest(&temp.0).unwrap()));
    }

    #[test]
    fn predicted_map_replacement_revision_matches_a_reopened_snapshot() {
        let temp = fixture();
        let session = ProjectSession::open(&temp.0).unwrap();
        let planned = session
            .revision_after_map_file_replacement("Map0001.lmu", b"planned map")
            .unwrap();

        assert_eq!(
            session.project_revision(),
            revision_hash(&source_manifest(&temp.0).unwrap())
        );
        fs::write(temp.0.join("Map0001.lmu"), b"planned map").unwrap();

        let reopened = ProjectSession::open(&temp.0).unwrap();
        assert_eq!(planned, reopened.project_revision());
    }

    #[test]
    fn map_file_overrides_reconstruct_a_prior_revision_without_writing() {
        let temp = fixture();
        let initial = ProjectSession::open(&temp.0).unwrap();
        let initial_revision = initial.project_revision().to_owned();
        let before = fs::read(temp.0.join("Map0001.lmu")).unwrap();
        let planned = initial
            .revision_after_map_file_replacement("Map0001.lmu", b"planned map")
            .unwrap();
        fs::write(temp.0.join("Map0001.lmu"), b"planned map").unwrap();

        let applied = ProjectSession::open(&temp.0).unwrap();
        assert_eq!(applied.project_revision(), planned);
        let reconstructed = applied
            .revision_with_map_file_overrides(&BTreeMap::from([("Map0001.lmu".to_owned(), before)]))
            .unwrap();

        assert_eq!(reconstructed, initial_revision);
        assert_eq!(
            fs::read(temp.0.join("Map0001.lmu")).unwrap(),
            b"planned map"
        );
    }

    #[test]
    fn refresh_keeps_the_authorized_project_and_captures_the_saved_revision() {
        let temp = fixture();
        let session = ProjectSession::open(&temp.0).unwrap();
        let project_id = session.project_id().to_string();
        let previous_revision = session.project_revision().to_string();
        fs::write(temp.0.join("Map0001.lmu"), b"saved map").unwrap();

        let refreshed = session.refresh().unwrap();

        assert_eq!(refreshed.project_id(), project_id);
        assert_ne!(refreshed.project_revision(), previous_revision);
        assert!(refreshed.project_inspect().is_ok());
        assert_eq!(
            session.ensure_unchanged().unwrap_err().code,
            "snapshot_inconsistent"
        );
    }

    #[test]
    fn inspection_refuses_to_publish_after_an_authorized_snapshot_changes() {
        let temp = fixture();
        let session = ProjectSession::open(&temp.0).unwrap();
        fs::write(temp.0.join("Map0001.lmu"), b"new").unwrap();

        let error = session.inspection_report().unwrap_err();

        assert_eq!(error.code, "snapshot_inconsistent");
    }

    #[test]
    fn project_session_rejects_path_traversal_and_unauthorized_files() {
        let temp = fixture();
        let session = ProjectSession::open(&temp.0).unwrap();
        for path in ["../secret.lcf", "/etc/passwd", "Map9999.lmu", "RPG_RT.ini"] {
            assert!(session.authorized_lcf_path(path).is_err(), "{path}");
        }
        assert!(session.authorized_lcf_path("Map0001.lmu").is_ok());
    }

    #[test]
    fn project_encoding_is_read_only_from_supported_ini_sections() {
        let temp = fixture();
        assert_eq!(project_encoding_from_ini(&temp.0), None);

        fs::write(
            temp.0.join("RPG_RT.ini"),
            b"[RPG_RT]\nGameTitle=Test\nEncoding=1252\n",
        )
        .unwrap();
        assert_eq!(
            project_encoding_from_ini(&temp.0).as_deref(),
            Some("windows-1252")
        );

        fs::write(
            temp.0.join("RPG_RT.ini"),
            b"[RPG_RT]\nEncoding=1252\n[EasyRPG]\nEncoding=UTF-8\n",
        )
        .unwrap();
        assert_eq!(
            project_encoding_from_ini(&temp.0).as_deref(),
            Some("ambiguous")
        );

        fs::write(temp.0.join("RPG_RT.ini"), b"[RPG_RT]\nEncoding=unknown\n").unwrap();
        assert_eq!(
            project_encoding_from_ini(&temp.0).as_deref(),
            Some("unsupported:unknown")
        );
    }

    fn valid_encoding_evidence(
        project_id: &str,
        project_revision: &str,
    ) -> ProjectEncodingEvidence {
        ProjectEncodingEvidence {
            contract_version: ENCODING_EVIDENCE_VERSION.to_owned(),
            project_id: project_id.to_owned(),
            project_revision: project_revision.to_owned(),
            encoding: "windows-1252".to_owned(),
            editor_version: "1.1.2.1".to_owned(),
            runtime_version: "1.1.2.1".to_owned(),
            source_project_id: project_id.to_owned(),
            source_project_revision: project_revision.to_owned(),
            sample_lmu_path: "/tmp/sample/Map0001.lmu".to_owned(),
            source_lmu_sha256: "9".repeat(64),
            sample_lmu_sha256: "a".repeat(64),
            baseline_manifest_path: "/tmp/baseline.json".to_owned(),
            baseline_manifest_sha256: "8".repeat(64),
            editor_binary_sha256: "b".repeat(64),
            runtime_binary_sha256: "c".repeat(64),
            editor_capture_path: "/tmp/editor.png".to_owned(),
            editor_capture_sha256: "d".repeat(64),
            test_play_capture_path: "/tmp/testplay.png".to_owned(),
            test_play_capture_sha256: "e".repeat(64),
            punctuation_capture_path: "/tmp/punctuation.png".to_owned(),
            punctuation_capture_sha256: "f".repeat(64),
            probe_text: "ÁÉÍÓÚ ÀÂÊÔÛ ÃÕÇ; áéíóú àâêôû ãõç!".to_owned(),
            probe_bytes_hex: "c1c9cdd3da20c0c2cad4db20c3d5c73b20e1e9edf3fa20e0e2eaf4fb20e3f5e721"
                .to_owned(),
            punctuation_text: "€ “Sim!” — 50%".to_owned(),
            punctuation_bytes_hex: "80209353696d2194209720353025".to_owned(),
            test_play_confirmed: true,
        }
    }

    #[test]
    fn editor_runtime_encoding_evidence_is_bound_to_one_project_revision() {
        let temp = fixture();
        let initial = ProjectSession::open(&temp.0).unwrap();
        let evidence = valid_encoding_evidence(initial.project_id(), initial.project_revision());

        let verified =
            ProjectSession::open_with_encoding_evidence(&temp.0, Some(evidence.clone())).unwrap();
        let report = verified.project_inspect().unwrap();
        assert!(verified.encoding_evidence_active());
        assert_eq!(report["data"]["text_encoding"]["effective"], "windows-1252");
        assert_eq!(
            report["data"]["text_encoding"]["source"],
            "editor_runtime_evidence"
        );
        assert_eq!(
            report["data"]["text_encoding"]["evidence_sha256"]
                .as_str()
                .unwrap()
                .len(),
            71
        );

        fs::write(temp.0.join("Map0001.lmu"), b"changed revision").unwrap();
        let stale = ProjectSession::open_with_encoding_evidence(&temp.0, Some(evidence)).unwrap();
        let stale_report = stale.project_inspect().unwrap();
        assert!(!stale.encoding_evidence_active());
        assert_eq!(
            stale_report["data"]["text_encoding"]["effective"],
            Value::Null
        );
        assert_eq!(
            stale_report["data"]["text_encoding"]["source"],
            "unverified"
        );
    }

    #[test]
    fn actor_name_preview_requires_same_revision_encoding_evidence_and_never_writes() {
        let temp = fixture();
        let original_ldb = crate::lcf_lossless::tests::ldb_fixture(1, b"Brian");
        fs::write(temp.0.join("RPG_RT.ldb"), &original_ldb).unwrap();

        let unverified = ProjectSession::open(&temp.0).unwrap();
        let proposal = json!({
            "contract_version": "1.0",
            "project_id": unverified.project_id(),
            "project_revision": unverified.project_revision(),
            "kind": "character",
            "proposal": {
                "name": "Explorador Q",
                "role": "QA only",
                "base_actor_id": 1,
                "target_actor_id": 1,
                "current_name": "Brian",
                "attributes": {}
            }
        });
        let make_change_set = |project_id: &str, project_revision: &str| {
            serde_json::to_vec(&json!({
                "contract_version": "1.0",
                "project_id": project_id,
                "project_revision": project_revision,
                "proposal_sha256": change_set::proposal_sha256(&proposal).unwrap(),
                "human_approval_required": true,
                "operations": [{
                    "operation": "database.actor_name.replace",
                    "actor_id": 1,
                    "expected_name": "Brian",
                    "name": "Explorador Q",
                    "encoding": "windows-1252"
                }]
            }))
            .unwrap()
        };
        let change_set = make_change_set(unverified.project_id(), unverified.project_revision());

        let blocked = unverified
            .change_set_plan(&proposal, &change_set)
            .unwrap_err();
        assert_eq!(blocked.code, "project_encoding_unverified");
        assert_eq!(fs::read(temp.0.join("RPG_RT.ldb")).unwrap(), original_ldb);

        let evidence =
            valid_encoding_evidence(unverified.project_id(), unverified.project_revision());
        let verified =
            ProjectSession::open_with_encoding_evidence(&temp.0, Some(evidence)).unwrap();
        let preview = verified.change_set_plan(&proposal, &change_set).unwrap();
        assert_eq!(preview.source_file, "RPG_RT.ldb");
        assert_eq!(
            preview.operation["operation"],
            "database.actor_name.replace"
        );
        assert_eq!(
            preview.before_sha256.strip_prefix("sha256:"),
            Some(sha256(&original_ldb).as_str())
        );
        assert_ne!(preview.after_sha256, preview.before_sha256);
        assert!(!preview.write_applied);
        assert_eq!(preview.staging_status, "not_staged");
        assert_eq!(fs::read(temp.0.join("RPG_RT.ldb")).unwrap(), original_ldb);
    }

    #[test]
    fn blank_actor_creation_preview_is_revision_bound_and_never_writes() {
        let temp = fixture();
        let original_ldb = crate::lcf_lossless::tests::ldb_fixture(1, b"Brian");
        fs::write(temp.0.join("RPG_RT.ldb"), &original_ldb).unwrap();
        let session = ProjectSession::open(&temp.0).unwrap();
        let parameter_curves = json!({
            "max_hp": vec![101; 99],
            "max_sp": vec![202; 99],
            "attack": vec![303; 99],
            "defense": vec![404; 99],
            "spirit": vec![505; 99],
            "agility": vec![606; 99]
        });
        let skill_learnings = json!([
            {"level": 1, "skill_id": 7},
            {"level": 5, "skill_id": 36}
        ]);
        let proposal = json!({
            "contract_version": "1.0",
            "project_id": session.project_id(),
            "project_revision": session.project_revision(),
            "kind": "character",
            "title": "Exploradora experimental",
            "proposal": {
                "name": "Exploradora das Ruinas",
                "role": "QA only; personagem experimental, sem canon narrativo.",
                "base_actor_id": 1,
                "action": "create",
                "attributes": {},
                "database_references": [
                    {"category": "classes", "id": 1, "purpose": "classe verificada"},
                    {"category": "skills", "id": 7, "purpose": "habilidade inicial"},
                    {"category": "skills", "id": 36, "purpose": "habilidade de suporte"},
                    {"category": "battler_animations", "id": 2, "purpose": "pose de batalha selecionada"}
                ],
                "resource_references": ["Actor2", "Actor4"],
                "creation": {
                    "new_actor_id": 2,
                    "name": "Exploradora",
                    "title": "Ruinas",
                    "class_id": 1,
                    "initial_level": 3,
                    "final_level": 45,
                    "parameter_curves": parameter_curves,
                    "skill_learnings": skill_learnings,
                    "battler_animation_id": 2,
                    "character_graphic": {"name": "Actor4", "index": 0},
                    "face_graphic": {"name": "Actor2", "index": 8},
                    "default_profile": "rpgmaker2003-steam-1.1.2.1-blank-actor-v1"
                }
            }
        });
        let change_set = serde_json::to_vec(&json!({
            "contract_version": "1.0",
            "project_id": session.project_id(),
            "project_revision": session.project_revision(),
            "proposal_sha256": change_set::proposal_sha256(&proposal).unwrap(),
            "human_approval_required": true,
            "operations": [{
                "operation": "database.actor.create",
                "new_actor_id": 2,
                "name": "Exploradora",
                "title": "Ruinas",
                "class_id": 1,
                "initial_level": 3,
                "final_level": 45,
                "parameter_curves": parameter_curves,
                "skill_learnings": skill_learnings,
                "battler_animation_id": 2,
                "character_graphic": {"name": "Actor4", "index": 0},
                "face_graphic": {"name": "Actor2", "index": 8},
                "encoding": "ascii"
            }]
        }))
        .unwrap();

        let preview = session.change_set_plan(&proposal, &change_set).unwrap();
        assert_eq!(preview.source_file, "RPG_RT.ldb");
        assert_eq!(preview.operation["operation"], "database.actor.create");
        assert_eq!(preview.operation["new_actor_id"], 2);
        assert_eq!(preview.operation["created_from_blank_defaults"], false);
        assert_eq!(preview.operation["character_graphic"]["name"], "Actor4");
        assert_eq!(preview.operation["character_graphic"]["index"], 0);
        assert_eq!(preview.operation["face_graphic"]["name"], "Actor2");
        assert_eq!(preview.operation["face_graphic"]["index"], 8);
        assert_eq!(preview.operation["class_id"], 1);
        assert_eq!(preview.operation["initial_level"], 3);
        assert_eq!(preview.operation["final_level"], 45);
        assert_eq!(preview.operation["parameter_curves"]["max_hp"][0], 101);
        assert_eq!(preview.operation["parameter_curves"]["agility"][98], 606);
        assert_eq!(preview.operation["skill_learnings"][0]["skill_id"], 7);
        assert_eq!(preview.operation["skill_learnings"][1]["level"], 5);
        assert_eq!(preview.operation["battler_animation_id"], 2);
        assert_eq!(preview.operation["existing_actor_count"], 1);
        assert_eq!(preview.operation["preservation_verified"], true);
        assert_eq!(preview.readback_status, "structural_pass");
        assert_eq!(preview.staging_status, "not_staged");
        assert!(!preview.write_applied);
        let audit = crate::lcf_audit::audit_bytes(&preview.planned_bytes);
        assert_eq!(audit.status, "ok");
        assert!(audit.chunks.iter().any(|chunk| {
            chunk.logical_path == "Database.actors[id=2].Actor.parameters"
                && chunk.size == 99 * 6 * 2
        }));
        assert!(audit.chunks.iter().any(|chunk| {
            chunk.logical_path == "Database.actors[id=2].Actor.skills[id=1].Learning.skill_id"
        }));
        assert!(audit.chunks.iter().any(|chunk| {
            chunk.logical_path == "Database.actors[id=2].Actor.battler_animation"
        }));
        assert!(
            audit
                .chunks
                .iter()
                .any(|chunk| { chunk.logical_path == "Database.actors[id=2].Actor.name" })
        );

        if let Ok(converter) = std::env::var("SGD_MAKER_LCF2XML") {
            let directory = TempDir::new();
            let ldb_path = directory.0.join("RPG_RT.ldb");
            fs::write(&ldb_path, &preview.planned_bytes).unwrap();
            let result = Command::new(converter)
                .args(["--2k3", "--encoding", "windows-1252"])
                .arg(&ldb_path)
                .current_dir(&directory.0)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let xml = fs::read_to_string(directory.0.join("RPG_RT.edb")).unwrap();
            assert!(xml.contains("<Actor id=\"0001\">"));
            assert!(xml.contains("<name>Brian</name>"));
            assert!(xml.contains("<Actor id=\"0002\">"));
            assert!(xml.contains("<name>Exploradora</name>"));
            assert!(xml.contains("<title>Ruinas</title>"));
            assert!(xml.contains("<class_id>1</class_id>"));
            assert!(xml.contains("<initial_level>3</initial_level>"));
            assert!(xml.contains("<final_level>45</final_level>"));
            assert!(xml.contains("<character_name>Actor4</character_name>"));
            assert!(xml.contains("<character_index>0</character_index>"));
            assert!(xml.contains("<face_name>Actor2</face_name>"));
            assert!(xml.contains("<face_index>8</face_index>"));
            assert!(xml.contains("<battler_animation>2</battler_animation>"));
            assert!(xml.contains("<maxhp>101 101"));
            assert!(xml.contains("<maxsp>202 202"));
            assert!(xml.contains("<attack>303 303"));
            assert!(xml.contains("<defense>404 404"));
            assert!(xml.contains("<spirit>505 505"));
            assert!(xml.contains("<agility>606 606"));
            assert!(xml.contains(
                "<Learning id=\"0001\">\n      <level>1</level>\n      <skill_id>7</skill_id>"
            ));
            assert!(xml.contains(
                "<Learning id=\"0002\">\n      <level>5</level>\n      <skill_id>36</skill_id>"
            ));
            assert!(xml.contains("<class_id>0</class_id>"));
            assert!(xml.contains("<initial_level>1</initial_level>"));
            assert!(xml.contains("<final_level>50</final_level>"));
        }

        assert_eq!(fs::read(temp.0.join("RPG_RT.ldb")).unwrap(), original_ldb);

        let mut mismatched_curve_proposal = proposal.clone();
        mismatched_curve_proposal["proposal"]["creation"]["parameter_curves"]["attack"][0] =
            json!(999);
        let mut mismatched_curve_change_set: Value = serde_json::from_slice(&change_set).unwrap();
        mismatched_curve_change_set["proposal_sha256"] =
            json!(change_set::proposal_sha256(&mismatched_curve_proposal).unwrap());
        let mismatched_curve_change_set = serde_json::to_vec(&mismatched_curve_change_set).unwrap();
        assert_eq!(
            session
                .change_set_plan(&mismatched_curve_proposal, &mismatched_curve_change_set)
                .unwrap_err()
                .code,
            "proposal_operation_mismatch"
        );

        let mut mismatched_equipment_proposal = proposal.clone();
        mismatched_equipment_proposal["proposal"]["creation"]["initial_equipment"]["weapon_id"] =
            json!(18);
        let mut mismatched_equipment_change_set: Value =
            serde_json::from_slice(&change_set).unwrap();
        mismatched_equipment_change_set["proposal_sha256"] =
            json!(change_set::proposal_sha256(&mismatched_equipment_proposal).unwrap());
        let mismatched_equipment_change_set =
            serde_json::to_vec(&mismatched_equipment_change_set).unwrap();
        assert_eq!(
            session
                .change_set_plan(
                    &mismatched_equipment_proposal,
                    &mismatched_equipment_change_set
                )
                .unwrap_err()
                .code,
            "proposal_operation_mismatch"
        );

        let mut mismatched_skill_proposal = proposal.clone();
        mismatched_skill_proposal["proposal"]["creation"]["skill_learnings"][0]["skill_id"] =
            json!(36);
        let mut mismatched_skill_change_set: Value = serde_json::from_slice(&change_set).unwrap();
        mismatched_skill_change_set["proposal_sha256"] =
            json!(change_set::proposal_sha256(&mismatched_skill_proposal).unwrap());
        let mismatched_skill_change_set = serde_json::to_vec(&mismatched_skill_change_set).unwrap();
        assert_eq!(
            session
                .change_set_plan(&mismatched_skill_proposal, &mismatched_skill_change_set)
                .unwrap_err()
                .code,
            "proposal_operation_mismatch"
        );

        let mut mismatched_level_proposal = proposal.clone();
        mismatched_level_proposal["proposal"]["creation"]["final_level"] = json!(44);
        let mut mismatched_level_change_set: Value = serde_json::from_slice(&change_set).unwrap();
        mismatched_level_change_set["proposal_sha256"] =
            json!(change_set::proposal_sha256(&mismatched_level_proposal).unwrap());
        let mismatched_level_change_set = serde_json::to_vec(&mismatched_level_change_set).unwrap();
        assert_eq!(
            session
                .change_set_plan(&mismatched_level_proposal, &mismatched_level_change_set)
                .unwrap_err()
                .code,
            "proposal_operation_mismatch"
        );
        assert_eq!(fs::read(temp.0.join("RPG_RT.ldb")).unwrap(), original_ldb);

        let mut unclassed_proposal = proposal.clone();
        unclassed_proposal["proposal"]["creation"]
            .as_object_mut()
            .unwrap()
            .remove("class_id");
        unclassed_proposal["proposal"]["database_references"] = json!([
            {"category": "skills", "id": 7, "purpose": "habilidade inicial"},
            {"category": "skills", "id": 36, "purpose": "habilidade de suporte"},
            {"category": "battler_animations", "id": 2, "purpose": "pose selecionada"}
        ]);
        let mut unclassed_change_set: Value = serde_json::from_slice(&change_set).unwrap();
        unclassed_change_set["operations"][0]
            .as_object_mut()
            .unwrap()
            .remove("class_id");
        unclassed_change_set["proposal_sha256"] =
            json!(change_set::proposal_sha256(&unclassed_proposal).unwrap());
        let unclassed_change_set = serde_json::to_vec(&unclassed_change_set).unwrap();
        let unclassed_preview = session
            .change_set_plan(&unclassed_proposal, &unclassed_change_set)
            .unwrap();
        assert!(unclassed_preview.operation.get("class_id").is_none());

        let mut malformed_proposal = unclassed_proposal.clone();
        malformed_proposal["proposal"]["creation"]["class_id"] = Value::Null;
        let mut malformed_change_set: Value =
            serde_json::from_slice(&unclassed_change_set).unwrap();
        malformed_change_set["proposal_sha256"] =
            json!(change_set::proposal_sha256(&malformed_proposal).unwrap());
        let malformed_change_set = serde_json::to_vec(&malformed_change_set).unwrap();
        assert_eq!(
            session
                .change_set_plan(&malformed_proposal, &malformed_change_set)
                .unwrap_err()
                .code,
            "actor_creation_proposal_mismatch"
        );
        assert_eq!(fs::read(temp.0.join("RPG_RT.ldb")).unwrap(), original_ldb);

        let mut mismatched = proposal.clone();
        mismatched["proposal"]["creation"]["title"] = json!("Other");
        let err = session
            .change_set_plan(&mismatched, &change_set)
            .unwrap_err();
        assert_eq!(err.code, "proposal_operation_mismatch");
        assert_eq!(fs::read(temp.0.join("RPG_RT.ldb")).unwrap(), original_ldb);

        let mut malformed_resources = proposal.clone();
        malformed_resources["proposal"]["resource_references"] = json!(["Actor2", 4]);
        let err = session
            .change_set_plan(&malformed_resources, &change_set)
            .unwrap_err();
        assert_eq!(err.code, "proposal_operation_mismatch");
        assert_eq!(fs::read(temp.0.join("RPG_RT.ldb")).unwrap(), original_ldb);

        let mut duplicate_resources = proposal.clone();
        duplicate_resources["proposal"]["resource_references"] =
            json!(["Actor2", "Actor4", "Actor4"]);
        let err = session
            .change_set_plan(&duplicate_resources, &change_set)
            .unwrap_err();
        assert_eq!(err.code, "proposal_operation_mismatch");
        assert_eq!(fs::read(temp.0.join("RPG_RT.ldb")).unwrap(), original_ldb);

        let mut mismatched_graphic = serde_json::from_slice::<Value>(&change_set).unwrap();
        mismatched_graphic["operations"][0]["face_graphic"]["index"] = json!(7);
        let mismatched_graphic = serde_json::to_vec(&mismatched_graphic).unwrap();
        let err = session
            .change_set_plan(&proposal, &mismatched_graphic)
            .unwrap_err();
        assert_eq!(err.code, "proposal_operation_mismatch");
        assert_eq!(fs::read(temp.0.join("RPG_RT.ldb")).unwrap(), original_ldb);
    }

    #[test]
    fn verified_encoding_continuity_is_bound_to_the_current_snapshot() {
        let temp = fixture();
        let original = ProjectSession::open(&temp.0).unwrap();
        let continuity = ProjectEncodingContinuity {
            project_id: original.project_id().to_owned(),
            base_revision: format!("sha256:{}", "a".repeat(64)),
            current_revision: original.project_revision().to_owned(),
            encoding: "windows-1252".to_owned(),
            evidence_sha256: format!("sha256:{}", "b".repeat(64)),
            transaction_ids: vec!["tx-000000000000000000000000".to_owned()],
        };

        let session = ProjectSession::open_with_encoding_continuity(&temp.0, continuity).unwrap();
        let inspection = session.project_inspect().unwrap();
        assert_eq!(
            inspection["data"]["text_encoding"]["source"],
            "editor_runtime_evidence_continuity"
        );
        assert_eq!(
            inspection["data"]["text_encoding"]["base_project_revision"],
            format!("sha256:{}", "a".repeat(64))
        );
        assert!(session.encoding_evidence_active());

        fs::write(temp.0.join("Map0001.lmu"), b"external change").unwrap();
        let refreshed = session.refresh().unwrap();
        assert_eq!(
            refreshed.project_revision(),
            revision_hash(&source_manifest(&temp.0).unwrap())
        );
        assert!(!refreshed.encoding_evidence_active());
    }

    #[test]
    fn encoding_evidence_rejects_invalid_probe_and_conflicting_ini_declaration() {
        let temp = fixture();
        let project = ProjectSession::open(&temp.0).unwrap();
        let mut evidence =
            valid_encoding_evidence(project.project_id(), project.project_revision());
        evidence.probe_bytes_hex = "00".to_owned();
        assert_eq!(
            evidence.validate().unwrap_err().code,
            "encoding_evidence_invalid"
        );

        let evidence = valid_encoding_evidence(project.project_id(), project.project_revision());
        let (effective, source, _) = resolve_project_encoding(
            Some("UTF-8".to_owned()),
            Some(&evidence),
            project.project_id(),
            project.project_revision(),
        );
        assert_eq!(effective.as_deref(), Some("ambiguous"));
        assert_eq!(source, "conflicting_evidence");

        let (effective, source, _) =
            resolve_project_encoding(None, Some(&evidence), project.project_id(), "sha256:stale");
        assert_eq!(effective, None);
        assert_eq!(source, "unverified");
    }

    #[cfg(unix)]
    #[test]
    fn project_session_rejects_symlinked_source_files() {
        use std::os::unix::fs::symlink;
        let temp = fixture();
        let outside = TempDir::new();
        fs::write(outside.0.join("secret.lmu"), b"secret").unwrap();
        fs::remove_file(temp.0.join("Map0001.lmu")).unwrap();
        symlink(outside.0.join("secret.lmu"), temp.0.join("Map0001.lmu")).unwrap();
        assert_eq!(
            ProjectSession::open(&temp.0).unwrap_err().code,
            "symlink_not_allowed"
        );
    }

    #[test]
    fn project_ids_do_not_include_the_canonical_path_in_plain_text() {
        let temp = fixture();
        let session = ProjectSession::open(&temp.0).unwrap();
        assert!(
            !session
                .project_id()
                .contains(temp.0.to_string_lossy().as_ref())
        );
    }

    #[test]
    fn executable_npc_change_set_must_match_reviewed_targets_and_text() {
        let project_id = format!("sha256:{}", "a".repeat(64));
        let revision = format!("sha256:{}", "b".repeat(64));
        let proposal = json!({
            "project_id": project_id,
            "project_revision": revision,
            "kind": "npc",
            "proposal": {
                "map_id": 3,
                "name": "Guardiã",
                "x": 7,
                "y": 9,
                "template_event_id": 12,
                "dialogue_text": "Olá, viajante!"
            }
        });
        let change_set: ChangeSet = serde_json::from_value(json!({
            "contract_version": "1.0",
            "project_id": format!("sha256:{}", "a".repeat(64)),
            "project_revision": format!("sha256:{}", "b".repeat(64)),
            "proposal_sha256": format!("sha256:{}", "c".repeat(64)),
            "human_approval_required": true,
            "operations": [{
                "operation": "event.npc.create_from_template",
                "map_id": 3,
                "source_event_id": 12,
                "new_event_id": 13,
                "name": "Guardiã",
                "x": 7,
                "y": 9,
                "page_id": 1,
                "command_index": 2,
                "dialogue_line": "Olá, viajante!",
                "encoding": "windows-1252"
            }]
        }))
        .unwrap();

        bind_proposal_to_change_set(&proposal, &change_set, &project_id, &revision).unwrap();

        let mut changed_text = proposal.clone();
        changed_text["proposal"]["dialogue_text"] = json!("Outra fala");
        assert_eq!(
            bind_proposal_to_change_set(&changed_text, &change_set, &project_id, &revision)
                .unwrap_err()
                .code,
            "proposal_operation_mismatch"
        );

        let mut changed_template = proposal.clone();
        changed_template["proposal"]["template_event_id"] = json!(11);
        assert_eq!(
            bind_proposal_to_change_set(&changed_template, &change_set, &project_id, &revision)
                .unwrap_err()
                .code,
            "proposal_operation_mismatch"
        );

        let mut stale_proposal = proposal.clone();
        stale_proposal["project_revision"] = json!(format!("sha256:{}", "d".repeat(64)));
        assert_eq!(
            bind_proposal_to_change_set(&stale_proposal, &change_set, &project_id, &revision)
                .unwrap_err()
                .code,
            "proposal_revision_mismatch"
        );
    }

    #[test]
    fn fresh_npc_change_set_must_match_every_reviewed_creation_field() {
        let project_id = format!("sha256:{}", "a".repeat(64));
        let revision = format!("sha256:{}", "b".repeat(64));
        let proposal = json!({
            "project_id": project_id,
            "project_revision": revision,
            "kind": "npc",
            "proposal": {
                "map_id": 2,
                "new_event_id": 20,
                "name": "Mercador",
                "x": 8,
                "y": 6,
                "layer": "same",
                "origin": { "x": 10, "y": 6 },
                "runtime_state": { "variables": { "100": 0 } },
                "graphic": { "filename": "People2", "index": 3 },
                "dialogue_text": "Olá, viajante!"
            }
        });
        let change_set: ChangeSet = serde_json::from_value(json!({
            "contract_version": "1.0",
            "project_id": format!("sha256:{}", "a".repeat(64)),
            "project_revision": format!("sha256:{}", "b".repeat(64)),
            "proposal_sha256": format!("sha256:{}", "c".repeat(64)),
            "human_approval_required": true,
            "operations": [{
                "operation": "event.npc.create",
                "map_id": 2,
                "new_event_id": 20,
                "name": "Mercador",
                "x": 8,
                "y": 6,
                "layer": "same",
                "origin": { "x": 10, "y": 6 },
                "runtime_state": { "variables": { "100": 0 } },
                "graphic": { "filename": "People2", "index": 3 },
                "dialogue_text": "Olá, viajante!",
                "encoding": "windows-1252"
            }]
        }))
        .unwrap();

        bind_proposal_to_change_set(&proposal, &change_set, &project_id, &revision).unwrap();

        for (field, value) in [
            ("new_event_id", json!(21)),
            ("name", json!("Outro nome")),
            ("x", json!(9)),
            ("layer", json!("below")),
            ("origin", json!({ "x": 9, "y": 6 })),
            ("runtime_state", json!({ "variables": { "100": 1 } })),
            ("graphic", json!({ "filename": "People2", "index": 4 })),
            ("dialogue_text", json!("Outra fala")),
        ] {
            let mut changed = proposal.clone();
            changed["proposal"][field] = value;
            assert_eq!(
                bind_proposal_to_change_set(&changed, &change_set, &project_id, &revision)
                    .unwrap_err()
                    .code,
                "proposal_operation_mismatch",
                "field {field} must be bound to the reviewed executable operation"
            );
        }
    }

    #[test]
    fn executable_dialogue_change_set_must_match_exact_target_and_text() {
        let project_id = format!("sha256:{}", "a".repeat(64));
        let revision = format!("sha256:{}", "b".repeat(64));
        let proposal = json!({
            "project_id": project_id,
            "project_revision": revision,
            "kind": "event",
            "proposal": {
                "map_id": 3,
                "target_event_id": 12,
                "target_page_id": 2,
                "target_command_index": 5,
                "dialogue_text": "A porta se abriu."
            }
        });
        let change_set: ChangeSet = serde_json::from_value(json!({
            "contract_version": "1.0",
            "project_id": format!("sha256:{}", "a".repeat(64)),
            "project_revision": format!("sha256:{}", "b".repeat(64)),
            "proposal_sha256": format!("sha256:{}", "c".repeat(64)),
            "human_approval_required": true,
            "operations": [{
                "operation": "event.message_line.replace",
                "map_id": 3,
                "event_id": 12,
                "page_id": 2,
                "command_index": 5,
                "text": "A porta se abriu.",
                "encoding": "windows-1252"
            }]
        }))
        .unwrap();

        bind_proposal_to_change_set(&proposal, &change_set, &project_id, &revision).unwrap();

        let mut changed_target = proposal.clone();
        changed_target["proposal"]["target_command_index"] = json!(4);
        assert_eq!(
            bind_proposal_to_change_set(&changed_target, &change_set, &project_id, &revision)
                .unwrap_err()
                .code,
            "proposal_operation_mismatch"
        );
    }

    #[test]
    #[ignore = "fixture local R01; defina SGD_MAKER_R07_QA_FIXTURE e execute com --ignored"]
    fn r01_fixture_plans_a_new_npc_in_memory_and_preserves_existing_event_records() {
        let root = std::env::var_os("SGD_MAKER_R07_QA_FIXTURE")
            .expect("SGD_MAKER_R07_QA_FIXTURE deve apontar ao clone R01 descartável");
        let project = ProjectSession::open(&root).unwrap();
        let project_id = project.project_id().to_owned();
        let project_revision = project.project_revision().to_owned();
        let before = project.map_read(2).unwrap();
        let before_events = before["data"]["events"].clone();
        let plan = project
            .plan_npc_candidate(NpcCandidateRequest {
                project_id: project_id.clone(),
                project_revision: project_revision.clone(),
                map_id: 2,
                event_id: 20,
                name: "R07 NPC Candidate".to_owned(),
                position: Position { x: 8, y: 6 },
                layer: NpcLayer::Same,
                origin: Position { x: 10, y: 6 },
                movement: crate::lcf_lossless::NpcMovement::Stationary,
                movement_route: None,
                runtime_state: RuntimeState {
                    variables: BTreeMap::from([(100, 0)]),
                    ..RuntimeState::default()
                },
                graphic: None,
            })
            .unwrap();
        let after = project.map_read(2).unwrap();
        let reopened = ProjectSession::open(&root).unwrap();

        assert_eq!(plan.project_id, project_id);
        assert_eq!(plan.project_revision, project_revision);
        assert_eq!(plan.candidate.id, 20);
        assert_eq!(plan.candidate.position, Position { x: 8, y: 6 });
        assert_eq!(plan.passability.status, "PASSABLE");
        assert_eq!(plan.passability.entry, "PASSABLE");
        assert_eq!(plan.passability.interaction_access, "PASSABLE");
        assert_eq!(
            plan.passability.reachable_interaction_position,
            Some(Position { x: 8, y: 5 })
        );
        assert_eq!(before_events, after["data"]["events"]);
        assert_eq!(reopened.project_revision(), project_revision);
        assert!(!plan.lcf_bytes_created);
        assert!(!plan.write_applied);
    }

    #[test]
    #[ignore = "fixture local R01; defina SGD_MAKER_R07_QA_FIXTURE e execute com --ignored"]
    fn r01_fixture_passability_matches_the_recorded_movement_samples() {
        let root = std::env::var_os("SGD_MAKER_R07_QA_FIXTURE")
            .expect("SGD_MAKER_R07_QA_FIXTURE deve apontar ao clone R01 descartável");
        let project = ProjectSession::open(root).unwrap();

        let move_data = |map_id, from, to, variable_100| {
            let query = MapPassabilityQuery {
                map_id,
                mode: QueryMode::Move,
                direction: None,
                from: Some(from),
                to: Some(to),
                start: None,
                goal: None,
                center: None,
                origin: None,
                radius: None,
                candidate_limit: None,
                hypothetical_blocked_positions: vec![],
                runtime_state: RuntimeState {
                    switches: BTreeMap::new(),
                    variables: BTreeMap::from([(100, variable_100)]),
                    ..RuntimeState::default()
                },
                max_nodes: None,
            };
            project.map_passability(&query).unwrap()
        };
        let move_status = |map_id, from, to, variable_100| {
            move_data(map_id, from, to, variable_100)["data"]["status"]
                .as_str()
                .unwrap()
                .to_owned()
        };

        assert_eq!(
            move_status(2, Position { x: 10, y: 6 }, Position { x: 10, y: 7 }, 0),
            "PASSABLE"
        );
        assert_eq!(
            move_status(2, Position { x: 10, y: 6 }, Position { x: 9, y: 6 }, 0),
            "PASSABLE"
        );
        assert_eq!(
            move_status(2, Position { x: 10, y: 6 }, Position { x: 10, y: 5 }, 0),
            "BLOCKED"
        );
        assert_eq!(
            move_status(2, Position { x: 10, y: 6 }, Position { x: 10, y: 5 }, 1),
            "PASSABLE"
        );

        let upper_mask_zero_over_autotile_28 =
            move_data(2, Position { x: 2, y: 12 }, Position { x: 2, y: 11 }, 0);
        assert_eq!(
            upper_mask_zero_over_autotile_28["data"]["status"],
            "BLOCKED"
        );
        assert_eq!(
            upper_mask_zero_over_autotile_28["data"]["details"]["destination"]["lower_tile_id"]
                .as_u64(),
            Some(4078)
        );
        assert_eq!(
            upper_mask_zero_over_autotile_28["data"]["details"]["destination"]["upper_tile_id"]
                .as_u64(),
            Some(10010)
        );
        assert_eq!(
            upper_mask_zero_over_autotile_28["data"]["details"]["destination"]["upper_mask"]
                .as_u64(),
            Some(0)
        );
        assert_eq!(
            upper_mask_zero_over_autotile_28["data"]["details"]["destination"]["rule"],
            "upper_layer_direction_block"
        );
        assert_eq!(
            upper_mask_zero_over_autotile_28["data"]["details"]["event_collision"]["status"],
            "NOT_NEEDED"
        );
        assert_eq!(
            move_status(2, Position { x: 5, y: 6 }, Position { x: 4, y: 6 }, 0),
            "BLOCKED"
        );
        assert_eq!(
            move_status(2, Position { x: 5, y: 1 }, Position { x: 4, y: 1 }, 0),
            "PASSABLE"
        );
        let reverse_autotile_opening =
            move_data(2, Position { x: 4, y: 1 }, Position { x: 5, y: 1 }, 0);
        assert_eq!(
            reverse_autotile_opening["data"]["status"].as_str(),
            Some("PASSABLE")
        );
        assert_eq!(
            reverse_autotile_opening["data"]["details"]["source"]["lower_tile_id"].as_u64(),
            Some(4535)
        );
        assert_eq!(
            reverse_autotile_opening["data"]["details"]["source"]["lower_autotile_id"].as_u64(),
            Some(35)
        );
        assert_eq!(
            reverse_autotile_opening["data"]["details"]["source"]["lower_mask"].as_u64(),
            Some(48)
        );
        assert_eq!(
            reverse_autotile_opening["data"]["details"]["destination"]["lower_tile_id"].as_u64(),
            Some(4533)
        );
        assert_eq!(
            reverse_autotile_opening["data"]["details"]["destination"]["lower_autotile_id"]
                .as_u64(),
            Some(33)
        );
        assert_eq!(
            reverse_autotile_opening["data"]["details"]["destination"]["lower_mask"].as_u64(),
            Some(48)
        );

        let autotile_32_blocked_entry =
            move_data(2, Position { x: 18, y: 2 }, Position { x: 17, y: 2 }, 0);
        assert_eq!(autotile_32_blocked_entry["data"]["status"], "BLOCKED");
        assert_eq!(
            autotile_32_blocked_entry["data"]["details"]["destination"]["lower_tile_id"].as_u64(),
            Some(4532)
        );
        assert_eq!(
            autotile_32_blocked_entry["data"]["details"]["destination"]["lower_autotile_id"]
                .as_u64(),
            Some(32)
        );
        assert_eq!(
            autotile_32_blocked_entry["data"]["details"]["destination"]["lower_mask"].as_u64(),
            Some(48)
        );
        assert_eq!(
            autotile_32_blocked_entry["data"]["details"]["destination"]["upper_tile_id"].as_u64(),
            Some(10000)
        );
        assert_eq!(
            autotile_32_blocked_entry["data"]["details"]["destination"]["upper_mask"].as_u64(),
            Some(31)
        );
        assert_eq!(
            autotile_32_blocked_entry["data"]["details"]["destination"]["rule"],
            "lower_layer_direction_block"
        );
        assert_eq!(
            autotile_32_blocked_entry["data"]["details"]["event_collision"]["status"],
            "NOT_NEEDED"
        );

        let autotile_32_floor_control =
            move_data(2, Position { x: 18, y: 2 }, Position { x: 18, y: 3 }, 0);
        assert_eq!(autotile_32_floor_control["data"]["status"], "PASSABLE");
        assert_eq!(
            autotile_32_floor_control["data"]["details"]["destination"]["lower_tile_id"].as_u64(),
            Some(4066)
        );
        assert_eq!(
            autotile_32_floor_control["data"]["details"]["destination"]["lower_autotile_id"]
                .as_u64(),
            Some(16)
        );
        assert_eq!(
            autotile_32_floor_control["data"]["details"]["destination"]["lower_mask"].as_u64(),
            Some(15)
        );

        let autotile_39_blocked_entry =
            move_data(2, Position { x: 18, y: 9 }, Position { x: 17, y: 9 }, 0);
        assert_eq!(autotile_39_blocked_entry["data"]["status"], "BLOCKED");
        assert_eq!(
            autotile_39_blocked_entry["data"]["details"]["destination"]["lower_tile_id"].as_u64(),
            Some(4539)
        );
        assert_eq!(
            autotile_39_blocked_entry["data"]["details"]["destination"]["lower_autotile_id"]
                .as_u64(),
            Some(39)
        );
        assert_eq!(
            autotile_39_blocked_entry["data"]["details"]["destination"]["lower_mask"].as_u64(),
            Some(48)
        );
        assert_eq!(
            autotile_39_blocked_entry["data"]["details"]["destination"]["rule"],
            "lower_layer_direction_block"
        );
        assert_eq!(
            autotile_39_blocked_entry["data"]["details"]["event_collision"]["status"],
            "NOT_NEEDED"
        );

        let autotile_39_floor_control =
            move_data(2, Position { x: 18, y: 9 }, Position { x: 18, y: 8 }, 0);
        assert_eq!(autotile_39_floor_control["data"]["status"], "PASSABLE");
        assert_eq!(
            autotile_39_floor_control["data"]["details"]["destination"]["lower_tile_id"].as_u64(),
            Some(4066)
        );

        let autotile_39_floor_return =
            move_data(2, Position { x: 18, y: 8 }, Position { x: 18, y: 9 }, 0);
        assert_eq!(autotile_39_floor_return["data"]["status"], "PASSABLE");
        assert_eq!(
            autotile_39_floor_return["data"]["details"]["source"]["lower_tile_id"].as_u64(),
            Some(4066)
        );

        let autotile_42_opening =
            move_data(2, Position { x: 10, y: 13 }, Position { x: 10, y: 12 }, 0);
        assert_eq!(autotile_42_opening["data"]["status"], "PASSABLE");
        assert_eq!(
            autotile_42_opening["data"]["details"]["destination"]["lower_tile_id"].as_u64(),
            Some(4242)
        );
        assert_eq!(
            autotile_42_opening["data"]["details"]["destination"]["lower_autotile_id"].as_u64(),
            Some(42)
        );
        assert_eq!(
            autotile_42_opening["data"]["details"]["destination"]["lower_mask"].as_u64(),
            Some(15)
        );
        assert_eq!(
            autotile_42_opening["data"]["details"]["event_collision"]["status"],
            "PASSABLE"
        );

        let autotile_42_reverse =
            move_data(2, Position { x: 10, y: 12 }, Position { x: 10, y: 13 }, 0);
        assert_eq!(autotile_42_reverse["data"]["status"], "PASSABLE");
        assert_eq!(
            autotile_42_reverse["data"]["details"]["source"]["lower_tile_id"].as_u64(),
            Some(4242)
        );
        assert_eq!(
            autotile_42_reverse["data"]["details"]["source"]["lower_autotile_id"].as_u64(),
            Some(42)
        );
        assert_eq!(
            autotile_42_reverse["data"]["details"]["source"]["lower_mask"].as_u64(),
            Some(15)
        );

        let autotile_34_enter = move_data(2, Position { x: 9, y: 13 }, Position { x: 9, y: 14 }, 0);
        assert_eq!(autotile_34_enter["data"]["status"], "PASSABLE");
        assert_eq!(
            autotile_34_enter["data"]["details"]["destination"]["lower_tile_id"].as_u64(),
            Some(4234)
        );
        assert_eq!(
            autotile_34_enter["data"]["details"]["destination"]["lower_autotile_id"].as_u64(),
            Some(34)
        );
        assert_eq!(
            autotile_34_enter["data"]["details"]["destination"]["lower_mask"].as_u64(),
            Some(15)
        );
        assert_eq!(
            autotile_34_enter["data"]["details"]["event_collision"]["status"],
            "PASSABLE"
        );

        let autotile_34_exit = move_data(2, Position { x: 9, y: 14 }, Position { x: 10, y: 14 }, 0);
        assert_eq!(autotile_34_exit["data"]["status"], "PASSABLE");
        assert_eq!(
            autotile_34_exit["data"]["details"]["source"]["lower_tile_id"].as_u64(),
            Some(4234)
        );
        assert_eq!(
            autotile_34_exit["data"]["details"]["source"]["lower_autotile_id"].as_u64(),
            Some(34)
        );
        assert_eq!(
            autotile_34_exit["data"]["details"]["source"]["lower_mask"].as_u64(),
            Some(15)
        );
        assert_eq!(
            autotile_34_exit["data"]["details"]["event_collision"]["status"],
            "PASSABLE"
        );

        let autotile_34_return =
            move_data(2, Position { x: 10, y: 14 }, Position { x: 9, y: 14 }, 0);
        assert_eq!(autotile_34_return["data"]["status"], "PASSABLE");
        assert_eq!(
            autotile_34_return["data"]["details"]["destination"]["lower_autotile_id"].as_u64(),
            Some(34)
        );

        let autotile_34_leave = move_data(2, Position { x: 9, y: 14 }, Position { x: 9, y: 13 }, 0);
        assert_eq!(autotile_34_leave["data"]["status"], "PASSABLE");
        assert_eq!(
            autotile_34_leave["data"]["details"]["source"]["lower_autotile_id"].as_u64(),
            Some(34)
        );
        assert_eq!(
            autotile_34_leave["data"]["details"]["source"]["lower_mask"].as_u64(),
            Some(15)
        );

        let upper_layer_down = move_data(2, Position { x: 6, y: 8 }, Position { x: 6, y: 9 }, 0);
        assert_eq!(upper_layer_down["snapshot_consistent"], true);
        assert_eq!(upper_layer_down["data"]["status"], "PASSABLE");
        assert_eq!(
            upper_layer_down["data"]["details"]["source"]["upper_tile_id"].as_u64(),
            Some(10100)
        );
        assert_eq!(
            upper_layer_down["data"]["details"]["source"]["upper_mask"].as_u64(),
            Some(15)
        );
        assert_eq!(
            upper_layer_down["data"]["details"]["source"]["rule"],
            "upper_layer_allows_direction_without_above_flag"
        );
        assert_eq!(
            upper_layer_down["data"]["details"]["destination"]["lower_tile_id"].as_u64(),
            Some(4533)
        );
        assert_eq!(
            upper_layer_down["data"]["details"]["destination"]["lower_autotile_id"].as_u64(),
            Some(33)
        );
        assert_eq!(
            upper_layer_down["data"]["details"]["destination"]["lower_mask"].as_u64(),
            Some(48)
        );
        assert_eq!(
            upper_layer_down["data"]["details"]["destination"]["upper_tile_id"].as_u64(),
            Some(10000)
        );
        assert_eq!(
            upper_layer_down["data"]["details"]["destination"]["upper_mask"].as_u64(),
            Some(31)
        );
        assert_eq!(
            upper_layer_down["data"]["details"]["event_collision"]["status"],
            "PASSABLE"
        );

        let upper_layer_up = move_data(2, Position { x: 6, y: 9 }, Position { x: 6, y: 8 }, 0);
        assert_eq!(upper_layer_up["snapshot_consistent"], true);
        assert_eq!(upper_layer_up["data"]["status"], "PASSABLE");
        assert_eq!(
            upper_layer_up["data"]["details"]["source"]["upper_tile_id"].as_u64(),
            Some(10000)
        );
        assert_eq!(
            upper_layer_up["data"]["details"]["source"]["upper_mask"].as_u64(),
            Some(31)
        );
        assert_eq!(
            upper_layer_up["data"]["details"]["source"]["lower_tile_id"].as_u64(),
            Some(4533)
        );
        assert_eq!(
            upper_layer_up["data"]["details"]["source"]["lower_autotile_id"].as_u64(),
            Some(33)
        );
        assert_eq!(
            upper_layer_up["data"]["details"]["source"]["lower_mask"].as_u64(),
            Some(48)
        );
        assert_eq!(
            upper_layer_up["data"]["details"]["destination"]["upper_tile_id"].as_u64(),
            Some(10100)
        );
        assert_eq!(
            upper_layer_up["data"]["details"]["destination"]["upper_mask"].as_u64(),
            Some(15)
        );
        assert_eq!(
            upper_layer_up["data"]["details"]["event_collision"]["status"],
            "PASSABLE"
        );

        let observed_route_query = MapPassabilityQuery {
            map_id: 2,
            mode: QueryMode::Route,
            direction: None,
            from: None,
            to: None,
            start: Some(Position { x: 10, y: 6 }),
            goal: Some(Position { x: 6, y: 8 }),
            center: None,
            origin: None,
            radius: None,
            candidate_limit: None,
            hypothetical_blocked_positions: vec![],
            runtime_state: RuntimeState {
                switches: BTreeMap::new(),
                variables: BTreeMap::from([(100, 0)]),
                ..RuntimeState::default()
            },
            max_nodes: Some(500),
        };
        let observed_route = project.map_passability(&observed_route_query).unwrap();
        assert_eq!(observed_route["snapshot_consistent"], true);
        assert_eq!(observed_route["data"]["status"], "PASSABLE");
        assert_eq!(observed_route["data"]["reachable"], true);
        assert_eq!(
            observed_route["data"]["path"],
            json!([
                {"x": 10, "y": 6},
                {"x": 10, "y": 7},
                {"x": 10, "y": 8},
                {"x": 9, "y": 8},
                {"x": 8, "y": 8},
                {"x": 7, "y": 8},
                {"x": 6, "y": 8}
            ])
        );

        assert_eq!(
            move_status(2, Position { x: 4, y: 1 }, Position { x: 3, y: 1 }, 0),
            "BLOCKED"
        );

        let autotile_43_opening = move_data(3, Position { x: 6, y: 1 }, Position { x: 5, y: 1 }, 0);
        assert_eq!(autotile_43_opening["data"]["status"], "PASSABLE");
        assert_eq!(
            autotile_43_opening["data"]["details"]["destination"]["lower_tile_id"].as_u64(),
            Some(4143)
        );
        assert_eq!(
            autotile_43_opening["data"]["details"]["destination"]["lower_autotile_id"].as_u64(),
            Some(43)
        );
        assert_eq!(
            autotile_43_opening["data"]["details"]["destination"]["lower_mask"].as_u64(),
            Some(15)
        );

        let autotile_45_opening = move_data(3, Position { x: 5, y: 1 }, Position { x: 6, y: 1 }, 0);
        assert_eq!(autotile_45_opening["data"]["status"], "PASSABLE");
        assert_eq!(
            autotile_45_opening["data"]["details"]["destination"]["lower_tile_id"].as_u64(),
            Some(4145)
        );
        assert_eq!(
            autotile_45_opening["data"]["details"]["destination"]["lower_autotile_id"].as_u64(),
            Some(45)
        );
        assert_eq!(
            autotile_45_opening["data"]["details"]["destination"]["lower_mask"].as_u64(),
            Some(15)
        );

        let autotile_46_opening =
            move_data(3, Position { x: 10, y: 8 }, Position { x: 9, y: 8 }, 0);
        assert_eq!(autotile_46_opening["snapshot_consistent"], true);
        assert_eq!(autotile_46_opening["data"]["status"], "PASSABLE");
        assert_eq!(autotile_46_opening["data"]["map_id"], 3);
        assert_eq!(
            autotile_46_opening["data"]["details"]["destination"]["lower_tile_id"].as_u64(),
            Some(4096)
        );
        assert_eq!(
            autotile_46_opening["data"]["details"]["destination"]["lower_autotile_id"].as_u64(),
            Some(46)
        );
        assert_eq!(
            autotile_46_opening["data"]["details"]["destination"]["lower_mask"].as_u64(),
            Some(15)
        );
        assert_eq!(
            autotile_46_opening["data"]["details"]["event_collision"]["status"],
            "PASSABLE"
        );

        let autotile_46_reverse =
            move_data(3, Position { x: 9, y: 8 }, Position { x: 10, y: 8 }, 0);
        assert_eq!(autotile_46_reverse["snapshot_consistent"], true);
        assert_eq!(autotile_46_reverse["data"]["status"], "PASSABLE");
        assert_eq!(
            autotile_46_reverse["data"]["details"]["source"]["lower_tile_id"].as_u64(),
            Some(4096)
        );
        assert_eq!(
            autotile_46_reverse["data"]["details"]["source"]["lower_autotile_id"].as_u64(),
            Some(46)
        );
        assert_eq!(
            autotile_46_reverse["data"]["details"]["source"]["lower_mask"].as_u64(),
            Some(15)
        );
        assert_eq!(
            autotile_46_reverse["data"]["details"]["event_collision"]["status"],
            "PASSABLE"
        );

        let autotile_42_approach =
            move_data(3, Position { x: 4, y: 3 }, Position { x: 4, y: 2 }, 0);
        assert_eq!(autotile_42_approach["snapshot_consistent"], true);
        assert_eq!(autotile_42_approach["data"]["status"], "PASSABLE");
        assert_eq!(
            autotile_42_approach["data"]["details"]["destination"]["lower_tile_id"].as_u64(),
            Some(4142)
        );
        assert_eq!(
            autotile_42_approach["data"]["details"]["destination"]["lower_autotile_id"].as_u64(),
            Some(42)
        );
        assert_eq!(
            autotile_42_approach["data"]["details"]["destination"]["lower_mask"].as_u64(),
            Some(15)
        );
        assert_eq!(
            autotile_42_approach["data"]["details"]["event_collision"]["status"],
            "PASSABLE"
        );

        let autotile_42_return = move_data(3, Position { x: 4, y: 2 }, Position { x: 4, y: 3 }, 0);
        assert_eq!(autotile_42_return["data"]["status"], "PASSABLE");
        assert_eq!(
            autotile_42_return["data"]["details"]["source"]["lower_tile_id"].as_u64(),
            Some(4142)
        );
        assert_eq!(
            autotile_42_return["data"]["details"]["source"]["lower_autotile_id"].as_u64(),
            Some(42)
        );
        assert_eq!(
            autotile_42_return["data"]["details"]["source"]["lower_mask"].as_u64(),
            Some(15)
        );
        assert_eq!(
            autotile_42_return["data"]["details"]["event_collision"]["status"],
            "PASSABLE"
        );

        let autotile_46_mask_zero_blocked =
            move_data(3, Position { x: 4, y: 2 }, Position { x: 3, y: 2 }, 0);
        assert_eq!(autotile_46_mask_zero_blocked["snapshot_consistent"], true);
        assert_eq!(autotile_46_mask_zero_blocked["data"]["status"], "BLOCKED");
        assert_eq!(
            autotile_46_mask_zero_blocked["data"]["details"]["destination"]["lower_tile_id"]
                .as_u64(),
            Some(4196)
        );
        assert_eq!(
            autotile_46_mask_zero_blocked["data"]["details"]["destination"]["lower_autotile_id"]
                .as_u64(),
            Some(46)
        );
        assert_eq!(
            autotile_46_mask_zero_blocked["data"]["details"]["destination"]["lower_mask"].as_u64(),
            Some(0)
        );
        assert_eq!(
            autotile_46_mask_zero_blocked["data"]["details"]["destination"]["rule"],
            "lower_layer_direction_block"
        );
        assert_eq!(
            autotile_46_mask_zero_blocked["data"]["details"]["source"]["lower_tile_id"].as_u64(),
            Some(4142)
        );
        assert_eq!(
            autotile_46_mask_zero_blocked["data"]["details"]["event_collision"]["status"],
            "NOT_NEEDED"
        );

        let autotile_46_mask_zero_source_blocked =
            move_data(3, Position { x: 3, y: 2 }, Position { x: 4, y: 2 }, 0);
        assert_eq!(
            autotile_46_mask_zero_source_blocked["snapshot_consistent"],
            true
        );
        assert_eq!(
            autotile_46_mask_zero_source_blocked["data"]["status"],
            "BLOCKED"
        );
        assert_eq!(
            autotile_46_mask_zero_source_blocked["data"]["details"]["direction"],
            "right"
        );
        assert_eq!(
            autotile_46_mask_zero_source_blocked["data"]["details"]["source"]["x"].as_u64(),
            Some(3)
        );
        assert_eq!(
            autotile_46_mask_zero_source_blocked["data"]["details"]["source"]["y"].as_u64(),
            Some(2)
        );
        assert_eq!(
            autotile_46_mask_zero_source_blocked["data"]["details"]["source"]["lower_tile_id"]
                .as_u64(),
            Some(4196)
        );
        assert_eq!(
            autotile_46_mask_zero_source_blocked["data"]["details"]["source"]["lower_autotile_id"]
                .as_u64(),
            Some(46)
        );
        assert_eq!(
            autotile_46_mask_zero_source_blocked["data"]["details"]["source"]["lower_mask"]
                .as_u64(),
            Some(0)
        );
        assert_eq!(
            autotile_46_mask_zero_source_blocked["data"]["details"]["source"]["rule"],
            "lower_layer_direction_block"
        );
        assert_eq!(
            autotile_46_mask_zero_source_blocked["data"]["details"]["destination"]["lower_tile_id"]
                .as_u64(),
            Some(4142)
        );
        assert_eq!(
            autotile_46_mask_zero_source_blocked["data"]["details"]["destination"][
                "lower_autotile_id"
            ]
                .as_u64(),
            Some(42)
        );
        assert_eq!(
            autotile_46_mask_zero_source_blocked["data"]["details"]["destination"]["lower_mask"]
                .as_u64(),
            Some(15)
        );
        assert_eq!(
            autotile_46_mask_zero_source_blocked["data"]["details"]["destination"]["rule"],
            "lower_layer_direction_allow"
        );
        assert_eq!(
            autotile_46_mask_zero_source_blocked["data"]["details"]["destination"]["x"].as_u64(),
            Some(4)
        );
        assert_eq!(
            autotile_46_mask_zero_source_blocked["data"]["details"]["destination"]["y"].as_u64(),
            Some(2)
        );
        assert_eq!(
            autotile_46_mask_zero_source_blocked["data"]["details"]["event_collision"]["status"],
            "NOT_NEEDED"
        );

        project.ensure_unchanged().unwrap();

        let route_query = MapPassabilityQuery {
            map_id: 2,
            mode: QueryMode::Route,
            direction: None,
            from: None,
            to: None,
            start: Some(Position { x: 10, y: 6 }),
            goal: Some(Position { x: 5, y: 1 }),
            center: None,
            origin: None,
            radius: None,
            candidate_limit: None,
            hypothetical_blocked_positions: vec![],
            runtime_state: RuntimeState {
                switches: BTreeMap::new(),
                variables: BTreeMap::from([(100, 1)]),
                ..RuntimeState::default()
            },
            max_nodes: None,
        };
        let route = project.map_passability(&route_query).unwrap();
        assert_eq!(route["snapshot_consistent"], true);
        assert_eq!(route["data"]["status"], "UNKNOWN");
        assert_eq!(route["data"]["reachable"], serde_json::Value::Null);
        assert_eq!(
            route["data"]["reason"],
            "unknown_edges_prevented_conclusion"
        );
        assert_eq!(route["data"]["unknown_edges_seen"], 2);
    }

    #[test]
    #[ignore = "fixture local R01; varre arestas internas em uma sessão read-only"]
    fn r01_fixture_in_bounds_edge_inventory_is_consistent() {
        let root = std::env::var_os("SGD_MAKER_R07_QA_FIXTURE")
            .expect("SGD_MAKER_R07_QA_FIXTURE deve apontar ao clone R01 descartável");
        let project = ProjectSession::open(root).unwrap();
        project.ensure_unchanged().unwrap();
        let snapshot = project.inspection_snapshot().unwrap();
        let mut map_summaries = Vec::new();
        let mut total_edges = 0usize;
        let mut reference_edge_count = 0usize;
        let mut reference_edge = Value::Null;

        // Reuse one verified snapshot for the sweep; verify the source manifest
        // before and after instead of rehashing every input for every edge.
        for (&map_id, map) in &snapshot.passability.maps {
            let (Some(width), Some(height)) = (map.width, map.height) else {
                continue;
            };
            let mut status_counts = BTreeMap::<String, usize>::new();
            let mut incomplete_cause_edge_counts = BTreeMap::<String, usize>::new();
            let mut incomplete_edges_without_explicit_cause = 0usize;
            let mut signatures = BTreeMap::<String, (usize, Value, Value)>::new();
            let mut edge_count = 0usize;

            for y in 0..height {
                for x in 0..width {
                    let from = Position { x, y };
                    let mut targets = Vec::with_capacity(4);
                    if x > 0 {
                        targets.push(Position { x: x - 1, y });
                    }
                    if x + 1 < width {
                        targets.push(Position { x: x + 1, y });
                    }
                    if y > 0 {
                        targets.push(Position { x, y: y - 1 });
                    }
                    if y + 1 < height {
                        targets.push(Position { x, y: y + 1 });
                    }

                    for to in targets {
                        let query = MapPassabilityQuery {
                            map_id,
                            mode: QueryMode::Move,
                            direction: None,
                            from: Some(from),
                            to: Some(to),
                            start: None,
                            goal: None,
                            center: None,
                            origin: None,
                            radius: None,
                            candidate_limit: None,
                            hypothetical_blocked_positions: vec![],
                            runtime_state: RuntimeState::default(),
                            max_nodes: None,
                        };
                        let result = crate::passability::analyze(
                            &snapshot.passability,
                            &snapshot.report,
                            &query,
                        )
                        .expect("toda aresta interna adjacente tem resposta");
                        let status = result["status"]
                            .as_str()
                            .expect("status deve ser textual")
                            .to_owned();
                        assert!(matches!(
                            status.as_str(),
                            "PASSABLE" | "BLOCKED" | "UNKNOWN"
                        ));
                        assert_eq!(result["map_id"], map_id);
                        assert_eq!(result["from"], json!({"x": x, "y": y}));
                        assert_eq!(result["to"], json!({"x": to.x, "y": to.y}));
                        let analysis_complete =
                            result["analysis_complete"].as_bool().unwrap_or(false);
                        assert!(analysis_complete || status == "UNKNOWN");
                        *status_counts.entry(status.clone()).or_default() += 1;

                        let details = result.get("details").cloned().unwrap_or(Value::Null);

                        if !analysis_complete {
                            let causes = collect_incomplete_edge_causes(&result);
                            if causes.is_empty() {
                                incomplete_edges_without_explicit_cause += 1;
                            }
                            for cause in causes {
                                *incomplete_cause_edge_counts.entry(cause).or_default() += 1;
                            }
                        }

                        let source = &details["source"];
                        let destination = &details["destination"];
                        if map_id == 2
                            && from == (Position { x: 16, y: 1 })
                            && to == (Position { x: 17, y: 1 })
                        {
                            reference_edge_count += 1;
                            assert_eq!(status, "PASSABLE");
                            assert!(analysis_complete);
                            assert_eq!(details["direction"], "right");
                            assert_eq!(details["event_collision"]["status"], "PASSABLE");
                            assert_eq!(details["event_collision"]["blocked_by"], json!([]));
                            assert_eq!(source["lower_tile_id"], 4533);
                            assert_eq!(source["lower_autotile_id"], 33);
                            assert_eq!(source["lower_mask"], 48);
                            assert_eq!(source["rule"], "lower_wall_autotile_opening");
                            assert_eq!(destination["lower_tile_id"], 4537);
                            assert_eq!(destination["lower_autotile_id"], 37);
                            assert_eq!(destination["lower_mask"], 48);
                            assert_eq!(destination["rule"], "lower_wall_autotile_opening");
                            reference_edge = json!({
                                "map_id": map_id,
                                "from": from,
                                "to": to,
                                "status": status,
                                "direction": details["direction"],
                                "source": source,
                                "destination": destination,
                                "event_collision": details["event_collision"],
                            });
                        }
                        let signature = json!({
                            "status": status,
                            "analysis_complete": analysis_complete,
                            "reason": result["reason"]["code"].as_str(),
                            "direction": details["direction"],
                            "source_lower_tile_id": source["lower_tile_id"],
                            "source_lower_mask": source["lower_mask"],
                            "source_lower_autotile_id": source["lower_autotile_id"],
                            "source_lower_rule": source["rule"],
                            "source_upper_tile_id": source["upper_tile_id"],
                            "source_upper_mask": source["upper_mask"],
                            "destination_lower_tile_id": destination["lower_tile_id"],
                            "destination_lower_mask": destination["lower_mask"],
                            "destination_lower_autotile_id": destination["lower_autotile_id"],
                            "destination_lower_rule": destination["rule"],
                            "destination_upper_tile_id": destination["upper_tile_id"],
                            "destination_upper_mask": destination["upper_mask"],
                            "event_collision": details["event_collision"],
                        });
                        let key = signature.to_string();
                        let sample = json!({"from": from, "to": to, "details": details});
                        let entry = signatures.entry(key).or_insert((0, signature, sample));
                        entry.0 += 1;
                        edge_count += 1;
                    }
                }
            }

            assert_eq!(
                edge_count,
                ((width - 1) * height * 2 + width * (height - 1) * 2) as usize
            );
            total_edges += edge_count;
            let mut signature_inventory = signatures
                .into_values()
                .map(|(count, signature, sample)| {
                    json!({
                        "count": count,
                        "signature": signature,
                        "sample": sample,
                    })
                })
                .collect::<Vec<_>>();
            signature_inventory
                .sort_by_key(|item| std::cmp::Reverse(item["count"].as_u64().unwrap_or_default()));
            map_summaries.push(json!({
                "map_id": map_id,
                "width": width,
                "height": height,
                "in_bounds_directed_edges": edge_count,
                "status_counts": status_counts,
                "incomplete_cause_edge_counts": incomplete_cause_edge_counts,
                "incomplete_edges_without_explicit_cause": incomplete_edges_without_explicit_cause,
                "unique_edge_signatures": signature_inventory,
            }));
        }

        project.ensure_unchanged().unwrap();
        assert!(
            map_summaries
                .iter()
                .all(|map| map["incomplete_edges_without_explicit_cause"] == 0),
            "cada aresta incompleta deve registrar ao menos uma causa explícita"
        );
        assert!(total_edges > 0, "fixture deve conter pelo menos um mapa");
        assert_eq!(
            reference_edge_count, 1,
            "aresta de autotile ID 37 deve ocorrer uma vez"
        );
        println!(
            "R07_EDGE_INVENTORY={}",
            json!({
                "project_id": project.project_id(),
                "project_revision": project.project_revision(),
                "snapshot_consistent": true,
                "runtime_state": "omitted; only supplied switch/variable values are known",
                "out_of_map_edges": "not included",
                "total_in_bounds_directed_edges": total_edges,
                "rpg_maker_reference_edge": reference_edge,
                "maps": map_summaries,
            })
        );
    }
}
