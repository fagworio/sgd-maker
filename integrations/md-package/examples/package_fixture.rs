use sgd_md_package::{
    MANIFEST_ID, MANIFEST_TYPE, ManifestV1, SectionInput, encode, encode_manifest_v1,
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
