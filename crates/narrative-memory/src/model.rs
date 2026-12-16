use serde::{Deserialize, Serialize};
use std::fmt;

const MAX_PROJECT_ID_BYTES: usize = 71;
const MAX_SOURCE_REF_BYTES: usize = 1024;
const MAX_REFERENCE_ID_BYTES: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct ProjectId(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectIdError;

impl fmt::Display for ProjectIdError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("project ID must be a canonical sha256 identifier")
    }
}

impl std::error::Error for ProjectIdError {}

impl ProjectId {
    pub fn parse(value: impl Into<String>) -> Result<Self, ProjectIdError> {
        let value = value.into();
        let Some(hex) = value.strip_prefix("sha256:") else {
            return Err(ProjectIdError);
        };
        if value.len() != MAX_PROJECT_ID_BYTES
            || hex.len() != 64
            || !hex
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(ProjectIdError);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProjectId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for ProjectId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::parse(value).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryEntityKind {
    Character,
    Place,
    Faction,
    Relationship,
    Quest,
    WorldHistory,
    Event,
    NarrativeRule,
    UserDecision,
    Suggestion,
}

impl MemoryEntityKind {
    pub(crate) fn as_db(self) -> &'static str {
        match self {
            Self::Character => "character",
            Self::Place => "place",
            Self::Faction => "faction",
            Self::Relationship => "relationship",
            Self::Quest => "quest",
            Self::WorldHistory => "world_history",
            Self::Event => "event",
            Self::NarrativeRule => "narrative_rule",
            Self::UserDecision => "user_decision",
            Self::Suggestion => "suggestion",
        }
    }

    pub(crate) fn from_db(value: &str) -> Option<Self> {
        Some(match value {
            "character" => Self::Character,
            "place" => Self::Place,
            "faction" => Self::Faction,
            "relationship" => Self::Relationship,
            "quest" => Self::Quest,
            "world_history" => Self::WorldHistory,
            "event" => Self::Event,
            "narrative_rule" => Self::NarrativeRule,
            "user_decision" => Self::UserDecision,
            "suggestion" => Self::Suggestion,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryState {
    InGameFact,
    UserApproved,
    AiSuggestion,
    Hypothesis,
    Stale,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryDecision {
    Approve,
    Reject,
}

impl MemoryState {
    pub(crate) fn as_db(self) -> &'static str {
        match self {
            Self::InGameFact => "in_game_fact",
            Self::UserApproved => "user_approved",
            Self::AiSuggestion => "ai_suggestion",
            Self::Hypothesis => "hypothesis",
            Self::Stale => "stale",
            Self::Rejected => "rejected",
        }
    }

    pub(crate) fn from_db(value: &str) -> Option<Self> {
        Some(match value {
            "in_game_fact" => Self::InGameFact,
            "user_approved" => Self::UserApproved,
            "ai_suggestion" => Self::AiSuggestion,
            "hypothesis" => Self::Hypothesis,
            "stale" => Self::Stale,
            "rejected" => Self::Rejected,
            _ => return None,
        })
    }

    pub(crate) fn can_be_created_without_user_decision(self) -> bool {
        matches!(
            self,
            Self::InGameFact | Self::AiSuggestion | Self::Hypothesis
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryOrigin {
    ProjectLcf,
    AuthorizedDocument,
    User,
    Agent,
}

impl MemoryOrigin {
    pub(crate) fn as_db(self) -> &'static str {
        match self {
            Self::ProjectLcf => "project_lcf",
            Self::AuthorizedDocument => "authorized_document",
            Self::User => "user",
            Self::Agent => "agent",
        }
    }

    pub(crate) fn from_db(value: &str) -> Option<Self> {
        Some(match value {
            "project_lcf" => Self::ProjectLcf,
            "authorized_document" => Self::AuthorizedDocument,
            "user" => Self::User,
            "agent" => Self::Agent,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryReferenceKind {
    MemoryRecord,
    ProjectMap,
    ProjectEvent,
    ProjectSwitch,
    ProjectVariable,
    Actor,
    Quest,
}

impl MemoryReferenceKind {
    pub(crate) fn as_db(self) -> &'static str {
        match self {
            Self::MemoryRecord => "memory_record",
            Self::ProjectMap => "project_map",
            Self::ProjectEvent => "project_event",
            Self::ProjectSwitch => "project_switch",
            Self::ProjectVariable => "project_variable",
            Self::Actor => "actor",
            Self::Quest => "quest",
        }
    }

    pub(crate) fn from_db(value: &str) -> Option<Self> {
        Some(match value {
            "memory_record" => Self::MemoryRecord,
            "project_map" => Self::ProjectMap,
            "project_event" => Self::ProjectEvent,
            "project_switch" => Self::ProjectSwitch,
            "project_variable" => Self::ProjectVariable,
            "actor" => Self::Actor,
            "quest" => Self::Quest,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemoryReference {
    pub kind: MemoryReferenceKind,
    pub target_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemoryDraft {
    pub entity_kind: MemoryEntityKind,
    pub title: String,
    pub content: String,
    pub state: MemoryState,
    pub origin: MemoryOrigin,
    /// LCF record ID, authorized document identifier, or auditable user/agent source.
    pub origin_reference: String,
    /// Exact project snapshot from which this project-scoped claim was made.
    pub project_revision: String,
    /// Optional content digest of the cited source record/document.
    pub evidence_sha256: Option<String>,
    pub references: Vec<MemoryReference>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemoryRecord {
    pub id: i64,
    pub project_id: ProjectId,
    pub entity_kind: MemoryEntityKind,
    pub title: String,
    pub content: String,
    pub state: MemoryState,
    pub origin: MemoryOrigin,
    pub origin_reference: String,
    pub project_revision: String,
    pub evidence_sha256: Option<String>,
    pub references: Vec<MemoryReference>,
    pub created_at_unix_ms: i64,
    pub updated_at_unix_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModelError {
    InvalidProjectId,
    InvalidProjectRevision,
    InvalidEvidenceDigest,
    InvalidOriginReference,
    InvalidStateOrigin,
    UserDecisionRequired,
    InvalidText,
    TooManyReferences,
    InvalidReference,
}

impl MemoryDraft {
    pub(crate) fn validate(&self) -> Result<(), ModelError> {
        if self.title.trim().is_empty()
            || self.title.len() > 512
            || self.content.trim().is_empty()
            || self.content.len() > 16 * 1024
            || self.title.contains('\0')
            || self.content.contains('\0')
        {
            return Err(ModelError::InvalidText);
        }
        if self.origin_reference.trim().is_empty()
            || self.origin_reference.len() > MAX_SOURCE_REF_BYTES
            || self.origin_reference.contains('\0')
        {
            return Err(ModelError::InvalidOriginReference);
        }
        if !is_sha256_identifier(&self.project_revision) {
            return Err(ModelError::InvalidProjectRevision);
        }
        if self
            .evidence_sha256
            .as_deref()
            .is_some_and(|digest| !is_sha256_identifier(digest))
        {
            return Err(ModelError::InvalidEvidenceDigest);
        }
        if self.references.len() > 64 {
            return Err(ModelError::TooManyReferences);
        }
        for reference in &self.references {
            if reference.target_id.trim().is_empty()
                || reference.target_id.len() > MAX_REFERENCE_ID_BYTES
                || reference.target_id.contains('\0')
            {
                return Err(ModelError::InvalidReference);
            }
        }
        if !self.state.can_be_created_without_user_decision() {
            return Err(ModelError::UserDecisionRequired);
        }
        match self.state {
            MemoryState::InGameFact
                if !matches!(
                    self.origin,
                    MemoryOrigin::ProjectLcf | MemoryOrigin::AuthorizedDocument
                ) =>
            {
                return Err(ModelError::InvalidStateOrigin);
            }
            MemoryState::AiSuggestion if self.origin != MemoryOrigin::Agent => {
                return Err(ModelError::InvalidStateOrigin);
            }
            MemoryState::Hypothesis
                if !matches!(self.origin, MemoryOrigin::Agent | MemoryOrigin::User) =>
            {
                return Err(ModelError::InvalidStateOrigin);
            }
            _ => {}
        }
        Ok(())
    }
}

pub(crate) fn is_sha256_identifier(value: &str) -> bool {
    let Some(hex) = value.strip_prefix("sha256:") else {
        return false;
    };
    hex.len() == 64
        && hex
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

impl TryFrom<String> for ProjectId {
    type Error = ProjectIdError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_id_requires_canonical_sha256_identifier() {
        assert!(ProjectId::parse(format!("sha256:{}", "a".repeat(64))).is_ok());
        assert_eq!(ProjectId::parse("project-one"), Err(ProjectIdError));
        assert_eq!(
            ProjectId::parse(format!("sha256:{}", "A".repeat(64))),
            Err(ProjectIdError)
        );
    }

    #[test]
    fn project_id_deserialization_preserves_canonical_invariant() {
        let valid = format!("\"sha256:{}\"", "a".repeat(64));
        assert!(serde_json::from_str::<ProjectId>(&valid).is_ok());
        assert!(serde_json::from_str::<ProjectId>("\"project-one\"").is_err());
    }
}
