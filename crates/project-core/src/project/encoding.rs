use super::CoreError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

const MAX_SOURCE_FILE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_SOURCE_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;
const MAX_SOURCE_FILES: usize = 4096;
pub(super) const ENCODING_EVIDENCE_VERSION: &str = "1.0";

#[derive(Debug, Clone)]
pub(super) struct SourceFile {
    pub(super) relative_path: String,
    pub(super) size: u64,
    pub(super) sha256: String,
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

pub(super) fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub(super) fn is_sha256_identifier(value: &str) -> bool {
    value.strip_prefix("sha256:").is_some_and(is_sha256_hex)
}

pub(super) fn is_hex(value: &str) -> bool {
    !value.is_empty()
        && value.len().is_multiple_of(2)
        && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub(super) fn source_manifest(root: &Path) -> Result<Vec<SourceFile>, CoreError> {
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

pub(super) fn revision_hash(files: &[SourceFile]) -> String {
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

pub(super) fn project_encoding_from_ini(root: &Path) -> Option<String> {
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

pub(super) fn resolve_project_encoding(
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

pub(super) fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

pub(super) fn is_map_filename(filename: &str) -> bool {
    let bytes = filename.as_bytes();
    bytes.len() == 11
        && &bytes[..3] == b"Map"
        && bytes[3..7].iter().all(u8::is_ascii_digit)
        && &bytes[7..] == b".lmu"
}

pub(super) fn is_authorized_revision_filename(filename: &str) -> bool {
    filename == "RPG_RT.ldb" || is_map_filename(filename)
}

pub(super) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(output, "{byte:02x}");
    }
    output
}
