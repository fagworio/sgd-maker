use sgd_md_package::{
    MANIFEST_ID, MANIFEST_TYPE, ManifestV1, SectionInput, encode, encode_manifest_v1,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = std::env::args_os()
        .nth(1)
        .ok_or("usage: max_sections_fixture OUTPUT")?;
    let manifest = encode_manifest_v1(&ManifestV1 {
        source_engine: *b"RM23",
        target_backend: *b"SGDK",
        compiler_version: [0, 1, 0],
        project_id: "sha256:max-sections".to_owned(),
        source_revision: "sha256:max-sections-revision".to_owned(),
    })?;
    let mut sections = Vec::with_capacity(256);
    for id in 0..255 {
        sections.push(SectionInput {
            section_type: *b"TST0",
            schema_version: 1,
            required: false,
            id,
            alignment: 1,
            bytes: Vec::new(),
        });
    }
    sections.push(SectionInput {
        section_type: MANIFEST_TYPE,
        schema_version: 1,
        required: true,
        id: MANIFEST_ID,
        alignment: 1,
        bytes: manifest,
    });
    std::fs::write(output, encode(0, &sections)?)?;
    Ok(())
}
