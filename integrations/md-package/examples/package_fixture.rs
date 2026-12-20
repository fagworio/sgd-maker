use sgd_md_package::{
    MANIFEST_ID, MANIFEST_TYPE, ManifestV1, PRESENTATION_BINDING_TYPE, PRESENTATION_STRING_TYPE,
    PRESENTATION_STYLE_TYPE, PRESENTATION_TYPE, PresentationAlignment, PresentationBindingFieldV1,
    PresentationBindingSourceV1, PresentationBindingV1, PresentationComponentV1, PresentationKind,
    PresentationSceneV1, PresentationStringV1, PresentationStyleV1, SectionInput, encode,
    encode_manifest_v1, encode_presentation_bindings_v1, encode_presentation_strings_v1,
    encode_presentation_styles_v1, encode_presentation_v1,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = std::env::args_os()
        .nth(1)
        .ok_or("usage: package_fixture OUTPUT")?;
    let manifest = encode_manifest_v1(&ManifestV1 {
        source_engine: *b"RM23",
        target_backend: *b"SGDK",
        compiler_version: [0, 1, 0],
        project_id: "sha256:fixture-a".to_owned(),
        source_revision: "sha256:revision-abc".to_owned(),
    })?;
    let package = encode(
        0x2,
        &[
            SectionInput {
                section_type: PRESENTATION_STYLE_TYPE,
                schema_version: 1,
                required: true,
                id: 0,
                alignment: 4,
                bytes: encode_presentation_styles_v1(&[
                    PresentationStyleV1 {
                        id: 1,
                        foreground_rgba: 0xFFFFFFFF,
                        background_rgba: 0x202030FF,
                    },
                    PresentationStyleV1 {
                        id: 2,
                        foreground_rgba: 0xE8E8FFFF,
                        background_rgba: 0x101018FF,
                    },
                    PresentationStyleV1 {
                        id: 3,
                        foreground_rgba: 0xFFFFFFFF,
                        background_rgba: 0x182840FF,
                    },
                    PresentationStyleV1 {
                        id: 4,
                        foreground_rgba: 0x40E080FF,
                        background_rgba: 0x101018FF,
                    },
                ])?,
            },
            SectionInput {
                section_type: PRESENTATION_BINDING_TYPE,
                schema_version: 1,
                required: true,
                id: 0,
                alignment: 4,
                bytes: encode_presentation_bindings_v1(&[
                    PresentationBindingV1 {
                        id: 1,
                        source: PresentationBindingSourceV1::Actor,
                        field: PresentationBindingFieldV1::Name,
                        entity_id: 1,
                    },
                    PresentationBindingV1 {
                        id: 2,
                        source: PresentationBindingSourceV1::Party,
                        field: PresentationBindingFieldV1::Count,
                        entity_id: 0,
                    },
                    PresentationBindingV1 {
                        id: 3,
                        source: PresentationBindingSourceV1::Actor,
                        field: PresentationBindingFieldV1::CurrentHp,
                        entity_id: 1,
                    },
                ])?,
            },
            SectionInput {
                section_type: PRESENTATION_STRING_TYPE,
                schema_version: 1,
                required: true,
                id: 0,
                alignment: 4,
                bytes: encode_presentation_strings_v1(&[
                    PresentationStringV1 {
                        id: 100,
                        value: "Status".to_owned(),
                    },
                    PresentationStringV1 {
                        id: 200,
                        value: "Inventory".to_owned(),
                    },
                ])?,
            },
            SectionInput {
                section_type: PRESENTATION_TYPE,
                schema_version: 1,
                required: true,
                id: 0,
                alignment: 4,
                bytes: encode_presentation_v1(&PresentationSceneV1 {
                    canvas_width: 320,
                    canvas_height: 224,
                    components: vec![
                        PresentationComponentV1 {
                            id: 1,
                            kind: PresentationKind::Window,
                            alignment: PresentationAlignment::Start,
                            x: 0,
                            y: 0,
                            width: 320,
                            height: 48,
                            style_id: 1,
                            binding_id: 0,
                            content_id: 0,
                        },
                        PresentationComponentV1 {
                            id: 2,
                            kind: PresentationKind::Text,
                            alignment: PresentationAlignment::Start,
                            x: 8,
                            y: 8,
                            width: 176,
                            height: 16,
                            style_id: 2,
                            binding_id: 1,
                            content_id: 100,
                        },
                    ],
                })?,
            },
            SectionInput {
                section_type: PRESENTATION_TYPE,
                schema_version: 1,
                required: true,
                id: 1,
                alignment: 4,
                bytes: encode_presentation_v1(&PresentationSceneV1 {
                    canvas_width: 320,
                    canvas_height: 224,
                    components: vec![
                        PresentationComponentV1 {
                            id: 1,
                            kind: PresentationKind::List,
                            alignment: PresentationAlignment::Center,
                            x: 16,
                            y: 24,
                            width: 288,
                            height: 144,
                            style_id: 3,
                            binding_id: 2,
                            content_id: 200,
                        },
                        PresentationComponentV1 {
                            id: 2,
                            kind: PresentationKind::Gauge,
                            alignment: PresentationAlignment::End,
                            x: 16,
                            y: 176,
                            width: 128,
                            height: 12,
                            style_id: 4,
                            binding_id: 3,
                            content_id: 0,
                        },
                    ],
                })?,
            },
            SectionInput {
                section_type: *b"BTTL",
                schema_version: 1,
                required: true,
                id: 4,
                alignment: 4,
                bytes: vec![0x10, 0x20, 0x30],
            },
            SectionInput {
                section_type: MANIFEST_TYPE,
                schema_version: 1,
                required: true,
                id: MANIFEST_ID,
                alignment: 4,
                bytes: manifest,
            },
            SectionInput {
                section_type: *b"NOTE",
                schema_version: 1,
                required: false,
                id: 1,
                alignment: 1,
                bytes: b"optional-note".to_vec(),
            },
            SectionInput {
                section_type: *b"TST0",
                schema_version: 1,
                required: false,
                id: 0,
                alignment: 4,
                bytes: vec![0x10, 0x20, 0x30],
            },
        ],
    )?;
    std::fs::write(output, package)?;
    Ok(())
}
