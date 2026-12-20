use sgd_md_package::{
    MANIFEST_ID, MANIFEST_TYPE, ManifestV1, PRESENTATION_TYPE, PresentationAlignment,
    PresentationComponentV1, PresentationKind, PresentationSceneV1, SectionInput, encode,
    encode_manifest_v1, encode_presentation_v1,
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
                            binding_id: 4,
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
                            binding_id: 5,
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
