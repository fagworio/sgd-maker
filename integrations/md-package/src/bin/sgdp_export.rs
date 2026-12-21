use serde_json::{Value, json};
use sgd_maker_project_core::ProjectSession;
use sgd_md_package::{
    INITIAL_PARTY_SCHEMA_VERSION, INITIAL_PARTY_TYPE, InitialPartySourceV1, InitialPartyV1,
    MANIFEST_ID, MANIFEST_TYPE, ManifestV1, SectionInput, encode, encode_initial_party_v1,
    encode_manifest_v1,
};
use std::path::PathBuf;

const COMPILER_VERSION: [u16; 3] = [0, 2, 0];

fn main() {
    if let Err(error) = run() {
        eprintln!("sgdp-export: {error}");
        std::process::exit(2);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let project_root = PathBuf::from(
        args.next()
            .ok_or("usage: sgdp-export PROJECT_ROOT PACKAGE_OUTPUT [REPORT_OUTPUT]")?,
    );
    let package_path = PathBuf::from(
        args.next()
            .ok_or("usage: sgdp-export PROJECT_ROOT PACKAGE_OUTPUT [REPORT_OUTPUT]")?,
    );
    let report_path = args.next().map(PathBuf::from);
    if args.next().is_some() {
        return Err("too many arguments".into());
    }
    let canonical_project = std::fs::canonicalize(&project_root)?;
    let package_target = resolve_output_path(&package_path)?;
    if package_target.starts_with(&canonical_project) {
        return Err("package output must be outside the source project".into());
    }
    let report_target = report_path
        .as_ref()
        .map(|path| resolve_output_path(path))
        .transpose()?;
    if let Some(target) = report_target.as_ref() {
        if target.starts_with(&canonical_project) {
            return Err("report output must be outside the source project".into());
        }
        if target == &package_target {
            return Err("package and report outputs must be different files".into());
        }
    }

    let session = ProjectSession::open(&project_root)?;
    let manifest = encode_manifest_v1(&ManifestV1 {
        source_engine: *b"RM23",
        target_backend: *b"SGDK",
        compiler_version: COMPILER_VERSION,
        project_id: session.project_id().to_owned(),
        source_revision: session.project_revision().to_owned(),
    })?;
    let inspection = session.project_inspect()?;
    let initial_party = initial_party_from_inspection(&inspection)?;
    let inspection_bytes = serde_json::to_vec(&inspection)?;
    let package = encode(
        0,
        &[
            SectionInput {
                section_type: MANIFEST_TYPE,
                schema_version: 1,
                required: true,
                id: MANIFEST_ID,
                alignment: 4,
                bytes: manifest,
            },
            SectionInput {
                section_type: *b"PINF",
                schema_version: 1,
                required: true,
                id: 0,
                alignment: 4,
                bytes: inspection_bytes,
            },
            SectionInput {
                section_type: *b"CATL",
                schema_version: 1,
                required: true,
                id: 0,
                alignment: 4,
                bytes: serde_json::to_vec(&collect_catalogs(&session)?)?,
            },
            SectionInput {
                section_type: INITIAL_PARTY_TYPE,
                schema_version: INITIAL_PARTY_SCHEMA_VERSION,
                required: true,
                id: 0,
                alignment: 4,
                bytes: encode_initial_party_v1(&initial_party)?,
            },
        ],
    )?;

    if session.project_revision() == "" {
        return Err("Project Core returned an empty revision".into());
    }
    std::fs::write(&package_target, &package)?;
    if let Some(path) = report_target {
        let report = format!(
            "{{\n  \"format\": \"SGDP\",\n  \"package_version\": \"1.0\",\n  \"compiler_version\": \"{}.{}.{}\",\n  \"project_id\": \"{}\",\n  \"source_revision\": \"{}\",\n  \"package_bytes\": {}\n}}\n",
            COMPILER_VERSION[0],
            COMPILER_VERSION[1],
            COMPILER_VERSION[2],
            session.project_id(),
            session.project_revision(),
            package.len()
        );
        std::fs::write(path, report)?;
    }
    println!(
        "exported SGDP v1 snapshot: project={} revision={} bytes={}",
        session.project_id(),
        session.project_revision(),
        package.len()
    );
    Ok(())
}

fn initial_party_from_inspection(
    inspection: &Value,
) -> Result<InitialPartyV1, Box<dyn std::error::Error>> {
    let party = inspection
        .pointer("/data/initial_party")
        .ok_or("Project Core inspection omitted initial_party")?;
    let diagnostics = inspection
        .pointer("/data/diagnostics")
        .and_then(Value::as_array)
        .ok_or("Project Core inspection omitted diagnostics")?;
    let source = match party.get("source").and_then(Value::as_str) {
        Some("database_system") => InitialPartySourceV1::DatabaseSystem,
        Some("default_actor_one") => InitialPartySourceV1::DefaultActorOne,
        _ => return Err("Project Core returned an unknown initial_party source".into()),
    };
    let actor_ids = party
        .get("actor_ids")
        .and_then(Value::as_array)
        .ok_or("Project Core initial_party omitted actor_ids")?
        .iter()
        .map(|id| {
            id.as_u64()
                .and_then(|value| u32::try_from(value).ok())
                .ok_or_else(|| "Project Core returned an invalid initial-party actor ID".into())
        })
        .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
    if diagnostics.iter().any(|diagnostic| {
        diagnostic.get("severity").and_then(Value::as_str) == Some("error")
            && diagnostic
                .get("code")
                .and_then(Value::as_str)
                .is_some_and(|code| code.starts_with("initial_party_"))
    }) {
        return Err("Project Core reported invalid initial-party references".into());
    }
    Ok(InitialPartyV1 { source, actor_ids })
}

fn collect_catalogs(session: &ProjectSession) -> Result<Value, Box<dyn std::error::Error>> {
    let mut catalogs = serde_json::Map::new();
    catalogs.insert(
        "maps".to_owned(),
        json!(collect_pages_from_first(
            session.map_list(0, Some(100))?,
            |offset| { Ok(session.map_list(offset, Some(100))?) }
        )?),
    );
    catalogs.insert(
        "actors".to_owned(),
        json!(collect_pages_from_first(
            session.actor_list(0, Some(100))?,
            |offset| { Ok(session.actor_list(offset, Some(100))?) }
        )?),
    );
    for category in [
        "classes",
        "skills",
        "items",
        "equipment",
        "enemies",
        "troops",
        "attributes",
        "states",
        "animations",
        "battler_animations",
    ] {
        let first_page = session.database_catalog_list(category, 0, Some(100))?;
        catalogs.insert(
            category.to_owned(),
            json!(collect_pages_from_first(first_page, |offset| {
                Ok(session.database_catalog_list(category, offset, Some(100))?)
            })?),
        );
    }
    Ok(json!({ "contract": "Project Core read-only catalog snapshot 1.0", "catalogs": catalogs }))
}

fn collect_pages_from_first<F>(
    first_page: Value,
    mut next_page: F,
) -> Result<Vec<Value>, Box<dyn std::error::Error>>
where
    F: FnMut(usize) -> Result<Value, Box<dyn std::error::Error>>,
{
    let mut page = first_page;
    let mut items = Vec::new();
    loop {
        page = page
            .get("data")
            .cloned()
            .ok_or("Project Core response omitted data envelope")?;
        let pagination = page
            .get("pagination")
            .ok_or("Project Core page omitted pagination")?;
        let offset = pagination
            .get("offset")
            .and_then(Value::as_u64)
            .ok_or("Project Core page omitted offset")? as usize;
        let limit = pagination
            .get("limit")
            .and_then(Value::as_u64)
            .ok_or("Project Core page omitted limit")? as usize;
        let page_items = page
            .get("items")
            .and_then(Value::as_array)
            .ok_or("Project Core page omitted items")?;
        items.extend(page_items.iter().cloned());
        if pagination
            .get("has_more")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            page = next_page(offset.saturating_add(limit))?;
        } else {
            break;
        }
    }
    Ok(items)
}

fn resolve_output_path(path: &std::path::Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    if path.exists() && std::fs::symlink_metadata(path)?.file_type().is_symlink() {
        return Err("output path must not be a symlink".into());
    }
    if path.exists() {
        return Ok(std::fs::canonicalize(path)?);
    }
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(std::path::Path::new("."));
    let canonical_parent = std::fs::canonicalize(parent)?;
    Ok(canonical_parent.join(path.file_name().ok_or("output path needs a filename")?))
}
