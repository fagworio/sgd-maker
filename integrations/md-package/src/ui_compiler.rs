//! Host-side compiler from a declarative presentation document to SGDP data.
//!
//! JSON is an authoring input only. The emitted package contains versioned,
//! validated binary sections and does not require a JSON parser at runtime.

use crate::{
    MANIFEST_ID, MANIFEST_TYPE, ManifestV1, PRESENTATION_BINDING_TYPE, PRESENTATION_STRING_TYPE,
    PRESENTATION_STYLE_TYPE, PRESENTATION_TYPE, PresentationAlignment, PresentationBindingFieldV1,
    PresentationBindingSourceV1, PresentationBindingV1, PresentationComponentV1, PresentationKind,
    PresentationSceneV1, PresentationStringV1, PresentationStyleV1, SectionInput, encode,
    encode_manifest_v1, encode_presentation_bindings_v1, encode_presentation_strings_v1,
    encode_presentation_styles_v1, encode_presentation_v1, encode_presentation_v2,
};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fmt;

const UI_COMPILER_VERSION: [u16; 3] = [0, 3, 0];

#[derive(Debug)]
pub enum UiCompileError {
    InvalidField(&'static str),
    UnknownField { scope: &'static str, field: String },
    InvalidEnum { field: &'static str, value: String },
    DuplicateScene(u32),
    UnsupportedDocumentVersion(u64),
    Json(serde_json::Error),
    Package(crate::PackageError),
}

impl fmt::Display for UiCompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidField(field) => write!(f, "invalid or missing field `{field}`"),
            Self::UnknownField { scope, field } => {
                write!(f, "unknown field `{field}` in {scope}")
            }
            Self::InvalidEnum { field, value } => {
                write!(f, "unsupported value `{value}` for `{field}`")
            }
            Self::DuplicateScene(id) => write!(f, "duplicate presentation scene id {id}"),
            Self::UnsupportedDocumentVersion(version) => {
                write!(f, "unsupported presentation document version {version}")
            }
            Self::Json(error) => write!(f, "invalid JSON: {error}"),
            Self::Package(error) => write!(f, "package validation failed: {error}"),
        }
    }
}

impl std::error::Error for UiCompileError {}

impl From<serde_json::Error> for UiCompileError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}

impl From<crate::PackageError> for UiCompileError {
    fn from(value: crate::PackageError) -> Self {
        Self::Package(value)
    }
}

/// Compiles a versioned JSON authoring document into an SGDP package.
///
/// Required top-level fields are `document_version`, `project_id`,
/// `source_revision`, `styles`, `bindings`, `strings`, and `scenes`. Every
/// scene contains an id, schema version, canvas and component array. The
/// low-level package encoder remains the authority for wire constraints and
/// cross-table references.
pub fn compile_presentation_json(source: &str) -> Result<Vec<u8>, UiCompileError> {
    let document: Value = serde_json::from_str(source)?;
    compile_document(&document)
}

fn compile_document(document: &Value) -> Result<Vec<u8>, UiCompileError> {
    validate_keys(
        document,
        "document",
        &[
            "document_version",
            "project_id",
            "source_revision",
            "styles",
            "bindings",
            "strings",
            "scenes",
        ],
    )?;
    let version = unsigned(document, "document_version")?;
    if version != 1 {
        return Err(UiCompileError::UnsupportedDocumentVersion(version));
    }
    let project_id = string(document, "project_id")?.to_owned();
    let source_revision = string(document, "source_revision")?.to_owned();
    let styles = parse_styles(array(document, "styles")?)?;
    let bindings = parse_bindings(array(document, "bindings")?)?;
    let strings = parse_strings(array(document, "strings")?)?;
    let scenes = parse_scenes(array(document, "scenes")?)?;
    if scenes.is_empty() {
        return Err(UiCompileError::InvalidField("scenes"));
    }

    let manifest = encode_manifest_v1(&ManifestV1 {
        source_engine: *b"RM23",
        target_backend: *b"SGDK",
        compiler_version: UI_COMPILER_VERSION,
        project_id,
        source_revision,
    })?;
    let mut sections = vec![
        SectionInput {
            section_type: MANIFEST_TYPE,
            schema_version: 1,
            required: true,
            id: MANIFEST_ID,
            alignment: 4,
            bytes: manifest,
        },
        SectionInput {
            section_type: PRESENTATION_STYLE_TYPE,
            schema_version: 1,
            required: true,
            id: 0,
            alignment: 4,
            bytes: encode_presentation_styles_v1(&styles)?,
        },
        SectionInput {
            section_type: PRESENTATION_BINDING_TYPE,
            schema_version: 1,
            required: true,
            id: 0,
            alignment: 4,
            bytes: encode_presentation_bindings_v1(&bindings)?,
        },
        SectionInput {
            section_type: PRESENTATION_STRING_TYPE,
            schema_version: 1,
            required: true,
            id: 0,
            alignment: 4,
            bytes: encode_presentation_strings_v1(&strings)?,
        },
    ];
    for (id, schema_version, scene) in scenes {
        let bytes = match schema_version {
            1 => encode_presentation_v1(&scene)?,
            2 => encode_presentation_v2(&scene)?,
            _ => return Err(UiCompileError::InvalidField("scenes[].schema_version")),
        };
        sections.push(SectionInput {
            section_type: PRESENTATION_TYPE,
            schema_version,
            required: true,
            id,
            alignment: 4,
            bytes,
        });
    }
    let package = encode(0, &sections)?;
    crate::decode(&package, 0)?.validate_presentation_references()?;
    Ok(package)
}

fn parse_styles(values: &[Value]) -> Result<Vec<PresentationStyleV1>, UiCompileError> {
    values
        .iter()
        .map(|value| {
            validate_keys(
                value,
                "styles[]",
                &["id", "foreground_rgba", "background_rgba"],
            )?;
            Ok(PresentationStyleV1 {
                id: u16_value(value, "id")?,
                foreground_rgba: u32_value(value, "foreground_rgba")?,
                background_rgba: u32_value(value, "background_rgba")?,
            })
        })
        .collect()
}

fn parse_bindings(values: &[Value]) -> Result<Vec<PresentationBindingV1>, UiCompileError> {
    values
        .iter()
        .map(|value| {
            validate_keys(value, "bindings[]", &["id", "source", "field", "entity_id"])?;
            let source_name = string(value, "source")?;
            let source = match source_name {
                "actor" => PresentationBindingSourceV1::Actor,
                "party" => PresentationBindingSourceV1::Party,
                "target" => PresentationBindingSourceV1::Target,
                "variable" => PresentationBindingSourceV1::Variable,
                "switch" => PresentationBindingSourceV1::Switch,
                "inventory" => PresentationBindingSourceV1::Inventory,
                other => {
                    return Err(UiCompileError::InvalidEnum {
                        field: "bindings[].source",
                        value: other.to_owned(),
                    });
                }
            };
            let field_name = string(value, "field")?;
            let field = match field_name {
                "name" => PresentationBindingFieldV1::Name,
                "current_hp" => PresentationBindingFieldV1::CurrentHp,
                "max_hp" => PresentationBindingFieldV1::MaxHp,
                "current_mp" => PresentationBindingFieldV1::CurrentMp,
                "max_mp" => PresentationBindingFieldV1::MaxMp,
                "atb" => PresentationBindingFieldV1::Atb,
                "level" => PresentationBindingFieldV1::Level,
                "gold" => PresentationBindingFieldV1::Gold,
                "count" => PresentationBindingFieldV1::Count,
                "value" => PresentationBindingFieldV1::Value,
                "enabled" => PresentationBindingFieldV1::Enabled,
                "visible" => PresentationBindingFieldV1::Visible,
                other => {
                    return Err(UiCompileError::InvalidEnum {
                        field: "bindings[].field",
                        value: other.to_owned(),
                    });
                }
            };
            Ok(PresentationBindingV1 {
                id: u16_value(value, "id")?,
                source,
                field,
                entity_id: u32_value(value, "entity_id")?,
            })
        })
        .collect()
}

fn parse_strings(values: &[Value]) -> Result<Vec<PresentationStringV1>, UiCompileError> {
    values
        .iter()
        .map(|value| {
            validate_keys(value, "strings[]", &["id", "value"])?;
            Ok(PresentationStringV1 {
                id: u32_value(value, "id")?,
                value: string(value, "value")?.to_owned(),
            })
        })
        .collect()
}

fn parse_scenes(values: &[Value]) -> Result<Vec<(u32, u16, PresentationSceneV1)>, UiCompileError> {
    let mut ids = BTreeSet::new();
    values
        .iter()
        .map(|value| {
            validate_keys(
                value,
                "scenes[]",
                &["id", "schema_version", "canvas", "components"],
            )?;
            let id = u32_value(value, "id")?;
            if !ids.insert(id) {
                return Err(UiCompileError::DuplicateScene(id));
            }
            let schema_version = u16_value(value, "schema_version")?;
            if schema_version != 1 && schema_version != 2 {
                return Err(UiCompileError::InvalidField("scenes[].schema_version"));
            }
            let canvas = field(value, "canvas")?;
            validate_keys(canvas, "scenes[].canvas", &["width", "height"])?;
            let components = array(value, "components")?
                .iter()
                .map(parse_component)
                .collect::<Result<Vec<_>, _>>()?;
            Ok((
                id,
                schema_version,
                PresentationSceneV1 {
                    canvas_width: u16_value(canvas, "width")?,
                    canvas_height: u16_value(canvas, "height")?,
                    components,
                },
            ))
        })
        .collect()
}

fn parse_component(value: &Value) -> Result<PresentationComponentV1, UiCompileError> {
    validate_keys(
        value,
        "scenes[].components[]",
        &[
            "id",
            "kind",
            "alignment",
            "x",
            "y",
            "width",
            "height",
            "style_id",
            "binding_id",
            "content_id",
        ],
    )?;
    let kind_name = string(value, "kind")?;
    let kind = match kind_name {
        "window" => PresentationKind::Window,
        "text" => PresentationKind::Text,
        "sprite" => PresentationKind::Sprite,
        "gauge" => PresentationKind::Gauge,
        "list" => PresentationKind::List,
        "cursor" => PresentationKind::Cursor,
        "portrait" => PresentationKind::Portrait,
        "menu" => PresentationKind::Menu,
        "dialogue" => PresentationKind::Dialogue,
        "indicator" => PresentationKind::Indicator,
        "animation" => PresentationKind::Animation,
        other => {
            return Err(UiCompileError::InvalidEnum {
                field: "scenes[].components[].kind",
                value: other.to_owned(),
            });
        }
    };
    let alignment_name = string(value, "alignment")?;
    let alignment = match alignment_name {
        "start" => PresentationAlignment::Start,
        "center" => PresentationAlignment::Center,
        "end" => PresentationAlignment::End,
        other => {
            return Err(UiCompileError::InvalidEnum {
                field: "scenes[].components[].alignment",
                value: other.to_owned(),
            });
        }
    };
    Ok(PresentationComponentV1 {
        id: u16_value(value, "id")?,
        kind,
        alignment,
        x: u16_value(value, "x")?,
        y: u16_value(value, "y")?,
        width: u16_value(value, "width")?,
        height: u16_value(value, "height")?,
        style_id: u16_value(value, "style_id")?,
        binding_id: u16_value(value, "binding_id")?,
        content_id: u32_value(value, "content_id")?,
    })
}

fn field<'a>(value: &'a Value, name: &'static str) -> Result<&'a Value, UiCompileError> {
    value.get(name).ok_or(UiCompileError::InvalidField(name))
}

fn validate_keys(
    value: &Value,
    scope: &'static str,
    allowed: &[&str],
) -> Result<(), UiCompileError> {
    let object = value
        .as_object()
        .ok_or(UiCompileError::InvalidField("object"))?;
    if let Some(key) = object.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(UiCompileError::UnknownField {
            scope,
            field: key.clone(),
        });
    }
    Ok(())
}

fn string<'a>(value: &'a Value, name: &'static str) -> Result<&'a str, UiCompileError> {
    field(value, name)?
        .as_str()
        .ok_or(UiCompileError::InvalidField(name))
}

fn unsigned(value: &Value, name: &'static str) -> Result<u64, UiCompileError> {
    field(value, name)?
        .as_u64()
        .ok_or(UiCompileError::InvalidField(name))
}

fn u16_value(value: &Value, name: &'static str) -> Result<u16, UiCompileError> {
    u16::try_from(unsigned(value, name)?).map_err(|_| UiCompileError::InvalidField(name))
}

fn u32_value(value: &Value, name: &'static str) -> Result<u32, UiCompileError> {
    u32::try_from(unsigned(value, name)?).map_err(|_| UiCompileError::InvalidField(name))
}

fn array<'a>(value: &'a Value, name: &'static str) -> Result<&'a [Value], UiCompileError> {
    field(value, name)?
        .as_array()
        .map(Vec::as_slice)
        .ok_or(UiCompileError::InvalidField(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ManifestV1View, decode_manifest_v1};

    const DOCUMENT: &str = r#"{
      "document_version": 1,
      "project_id": "sha256:project",
      "source_revision": "sha256:source",
      "styles": [{"id": 1, "foreground_rgba": 4294967295, "background_rgba": 269488383}],
      "bindings": [{"id": 1, "source": "actor", "field": "name", "entity_id": 1}],
      "strings": [{"id": 100, "value": "Status"}],
      "scenes": [
        {"id": 3, "schema_version": 1, "canvas": {"width": 320, "height": 224},
         "components": [{"id": 1, "kind": "text", "alignment": "start", "x": 8, "y": 8,
           "width": 100, "height": 16, "style_id": 1, "binding_id": 1, "content_id": 100}]},
        {"id": 8, "schema_version": 2, "canvas": {"width": 320, "height": 224},
         "components": [{"id": 2, "kind": "cursor", "alignment": "center", "x": 8, "y": 32,
           "width": 16, "height": 16, "style_id": 1, "binding_id": 0, "content_id": 0}]}
      ]
    }"#;

    fn sections(bytes: &[u8]) -> crate::PackageView<'_> {
        crate::decode(bytes, 0).unwrap()
    }

    #[test]
    fn compiles_declarative_scenes_into_validated_binary_sections() {
        let package = compile_presentation_json(DOCUMENT).unwrap();
        let decoded = sections(&package);
        decoded.validate_presentation_references().unwrap();
        let manifest = decoded
            .sections
            .iter()
            .find(|section| section.section_type == MANIFEST_TYPE)
            .unwrap();
        let ManifestV1View {
            compiler_version, ..
        } = decode_manifest_v1(manifest.bytes).unwrap();
        assert_eq!(compiler_version, [0, 3, 0]);
        assert_eq!(
            decoded
                .sections
                .iter()
                .filter(|section| section.section_type == PRESENTATION_TYPE)
                .count(),
            2
        );
        assert!(decoded.sections.iter().any(|section| {
            section.section_type == PRESENTATION_TYPE && section.bytes.starts_with(b"PUI1")
        }));
        assert!(decoded.sections.iter().any(|section| {
            section.section_type == PRESENTATION_TYPE && section.bytes.starts_with(b"PUI2")
        }));
    }

    #[test]
    fn rejects_unsupported_component_schema_and_dangling_references() {
        let wrong_component = DOCUMENT.replace("\"kind\": \"cursor\"", "\"kind\": \"webview\"");
        assert!(matches!(
            compile_presentation_json(&wrong_component),
            Err(UiCompileError::InvalidEnum { .. })
        ));
        let dangling_style = DOCUMENT.replace(
            "\"style_id\": 1, \"binding_id\": 1",
            "\"style_id\": 99, \"binding_id\": 1",
        );
        assert!(matches!(
            compile_presentation_json(&dangling_style),
            Err(UiCompileError::Package(
                crate::PackageError::InvalidPresentation
            ))
        ));
    }

    #[test]
    fn rejects_duplicate_scenes_and_future_document_versions() {
        let duplicate_scene = DOCUMENT.replace(
            "\"id\": 8, \"schema_version\": 2",
            "\"id\": 3, \"schema_version\": 2",
        );
        assert!(matches!(
            compile_presentation_json(&duplicate_scene),
            Err(UiCompileError::DuplicateScene(3))
        ));
        let future = DOCUMENT.replace("\"document_version\": 1", "\"document_version\": 2");
        assert!(matches!(
            compile_presentation_json(&future),
            Err(UiCompileError::UnsupportedDocumentVersion(2))
        ));
        let unknown = DOCUMENT.replace(
            "\"document_version\": 1",
            "\"document_version\": 1, \"runtime_hint\": \"ignored\"",
        );
        assert!(matches!(
            compile_presentation_json(&unknown),
            Err(UiCompileError::UnknownField { .. })
        ));
    }
}
