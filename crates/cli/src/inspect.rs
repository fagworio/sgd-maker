use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_INPUT_FILE_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Default, Serialize)]
struct InspectReport {
    status: String,
    engine: String,
    engine_version: Option<String>,
    liblcf_version: Option<String>,
    project_name: Option<String>,
    maps: Vec<MapInfo>,
    actors: Vec<ActorInfo>,
    events: Vec<EventInfo>,
    references: Vec<ResourceReference>,
    diagnostics: Vec<Diagnostic>,
}

#[derive(Serialize)]
struct MapInfo {
    id: u32,
    name: String,
    parent_id: Option<u32>,
    file: Option<String>,
}

#[derive(Serialize)]
struct ActorInfo {
    id: u32,
    name: String,
    character: Option<String>,
    face: Option<String>,
}

#[derive(Serialize)]
struct EventInfo {
    map_id: u32,
    id: u32,
    name: String,
    x: Option<i32>,
    y: Option<i32>,
    pages: usize,
    commands: usize,
}

#[derive(Ord, PartialOrd, Eq, PartialEq, Serialize)]
struct ResourceReference {
    source: String,
    field: String,
    value: String,
}

#[derive(Serialize)]
struct Diagnostic {
    severity: &'static str,
    code: &'static str,
    message: String,
}

#[derive(Clone)]
struct MapFile {
    id: u32,
    original_name: String,
}

struct TemporaryDirectory(PathBuf);

impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn run(project: &str, json: bool) -> ExitCode {
    let mut report = inspect_project(Path::new(project));
    let has_errors = report
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == "error");
    report.status = if has_errors {
        "error".to_string()
    } else if report
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == "warning")
    {
        "partial".to_string()
    } else {
        "ok".to_string()
    };

    if json {
        match serde_json::to_string_pretty(&report) {
            Ok(output) => println!("{output}"),
            Err(error) => {
                eprintln!("Não foi possível gerar JSON: {error}");
                return ExitCode::from(2);
            }
        }
    } else {
        print_summary(&report);
    }

    if has_errors {
        ExitCode::from(2)
    } else {
        ExitCode::SUCCESS
    }
}

fn inspect_project(project: &Path) -> InspectReport {
    let mut report = InspectReport {
        engine: "RPG Maker 2003 (modo --2k3)".to_string(),
        engine_version: None,
        liblcf_version: liblcf_version(),
        ..InspectReport::default()
    };

    let root = match fs::canonicalize(project) {
        Ok(path) if path.is_dir() => path,
        Ok(_) => {
            error(
                &mut report,
                "project_not_directory",
                "O caminho informado não é uma pasta de projeto.",
            );
            return report;
        }
        Err(_) => {
            error(
                &mut report,
                "project_not_found",
                "A pasta de projeto não foi encontrada ou não pode ser lida.",
            );
            return report;
        }
    };

    report.project_name = root
        .file_name()
        .map(|name| name.to_string_lossy().to_string());

    let database = find_case_insensitive(&root, "RPG_RT.ldb");
    let map_tree = find_case_insensitive(&root, "RPG_RT.lmt");
    let ini = find_case_insensitive(&root, "RPG_RT.ini");
    let map_files = find_map_files(&root, &mut report);

    let Some(database) = database else {
        error(
            &mut report,
            "database_missing",
            "O projeto não contém RPG_RT.ldb.",
        );
        return report;
    };
    let Some(map_tree) = map_tree else {
        error(
            &mut report,
            "map_tree_missing",
            "O projeto não contém RPG_RT.lmt.",
        );
        return report;
    };

    let mut inputs = vec![database.clone(), map_tree.clone()];
    inputs.extend(ini.iter().cloned());
    inputs.extend(map_files.iter().map(|map| root.join(&map.original_name)));
    for input in &inputs {
        match fs::metadata(input) {
            Ok(metadata) if metadata.len() > MAX_INPUT_FILE_BYTES => {
                error(
                    &mut report,
                    "input_too_large",
                    &format!(
                        "{} excede o limite de leitura de 256 MiB.",
                        input.file_name().unwrap_or_default().to_string_lossy()
                    ),
                );
            }
            Ok(_) => {}
            Err(_) => error(
                &mut report,
                "input_unreadable",
                &format!(
                    "{} não pode ser lido.",
                    input.file_name().unwrap_or_default().to_string_lossy()
                ),
            ),
        }
    }
    if report
        .diagnostics
        .iter()
        .any(|item| item.severity == "error")
    {
        return report;
    }

    if let Some(ini) = ini.as_ref() {
        match fs::read(ini) {
            Ok(bytes) => match read_ini_title(&bytes) {
                Ok(Some(title)) => {
                    report.project_name = Some(title);
                }
                Ok(None) => {}
                Err(_) => warning(
                    &mut report,
                    "ini_encoding_unsupported",
                    "RPG_RT.ini não está em UTF-8; o título não foi decodificado.",
                ),
            },
            Err(_) => warning(
                &mut report,
                "ini_unreadable",
                "RPG_RT.ini existe, mas não pôde ser lido.",
            ),
        }
    }

    let temp = match create_temporary_directory() {
        Ok(temp) => temp,
        Err(error_message) => {
            error(&mut report, "temporary_directory_failed", &error_message);
            return report;
        }
    };

    if copy_as(&database, &temp.0, "RPG_RT.ldb").is_err()
        || copy_as(&map_tree, &temp.0, "RPG_RT.lmt").is_err()
    {
        error(
            &mut report,
            "temporary_copy_failed",
            "Não foi possível preparar uma cópia temporária dos arquivos LCF.",
        );
        return report;
    }
    if let Some(ini) = ini.as_ref() {
        let _ = copy_as(ini, &temp.0, "RPG_RT.ini");
    }
    for map in &map_files {
        let source = root.join(&map.original_name);
        let name = format!("Map{:04}.lmu", map.id);
        if copy_as(&source, &temp.0, &name).is_err() {
            error(
                &mut report,
                "temporary_copy_failed",
                &format!("Não foi possível copiar {name} para a área temporária."),
            );
            return report;
        }
    }

    let mut input_names = vec!["RPG_RT.ldb".to_string(), "RPG_RT.lmt".to_string()];
    input_names.extend(map_files.iter().map(|map| format!("Map{:04}.lmu", map.id)));
    let Some(converter) = find_program("lcf2xml") else {
        error(
            &mut report,
            "lcf2xml_missing",
            "lcf2xml não foi encontrado no PATH nem em ~/.local/bin.",
        );
        return report;
    };
    let output = Command::new(converter)
        .current_dir(&temp.0)
        .env("PATH", expanded_path())
        .env("LD_LIBRARY_PATH", expanded_library_path())
        .arg("--2k3")
        .args(&input_names)
        .output();

    match output {
        Ok(output) if !output.status.success() => {
            let message = String::from_utf8_lossy(&output.stderr);
            error(
                &mut report,
                "lcf_conversion_failed",
                &format!(
                    "lcf2xml não conseguiu ler o projeto ({}): {}",
                    output.status,
                    first_line(&message)
                ),
            );
        }
        Err(error_message) => error(
            &mut report,
            "lcf_conversion_failed",
            &format!("Não foi possível iniciar lcf2xml: {error_message}"),
        ),
        _ => {}
    }

    parse_map_tree(&temp.0.join("RPG_RT.emt"), &mut report);
    parse_database(&temp.0.join("RPG_RT.edb"), &mut report);

    let map_files_by_id = map_files
        .iter()
        .map(|map| (map.id, map.original_name.clone()))
        .collect::<BTreeMap<_, _>>();
    let mut missing_maps = Vec::new();
    for map in &mut report.maps {
        map.file = map_files_by_id.get(&map.id).cloned();
        if map.id != 0 && map.file.is_none() {
            missing_maps.push(format!(
                "O mapa {} ({}) não tem o arquivo LMU correspondente.",
                map.id, map.name
            ));
        }
    }
    for message in missing_maps {
        error(&mut report, "map_file_missing", &message);
    }
    let known_map_ids = report
        .maps
        .iter()
        .map(|map| map.id)
        .collect::<BTreeSet<_>>();
    for map in &map_files {
        if !known_map_ids.contains(&map.id) {
            warning(
                &mut report,
                "orphan_map_file",
                &format!(
                    "{} não aparece na árvore de mapas RPG_RT.lmt.",
                    map.original_name
                ),
            );
        }
        let xml_path = temp.0.join(format!("Map{:04}.emu", map.id));
        parse_map_events(&xml_path, map.id, &mut report);
    }

    report.maps.sort_by_key(|map| map.id);
    report.actors.sort_by_key(|actor| actor.id);
    report.events.sort_by_key(|event| (event.map_id, event.id));
    report.references.sort();
    report.references.dedup();
    report
}

fn find_map_files(root: &Path, report: &mut InspectReport) -> Vec<MapFile> {
    let mut maps = Vec::new();
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(_) => {
            error(
                report,
                "project_unreadable",
                "Não foi possível listar a pasta do projeto.",
            );
            return maps;
        }
    };

    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => {
                warning(
                    report,
                    "directory_entry_unreadable",
                    "Uma entrada da pasta do projeto não pôde ser inspecionada.",
                );
                continue;
            }
        };
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(_) => continue,
        };
        if !file_type.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_ascii_lowercase();
        if !lower.starts_with("map") || !lower.ends_with(".lmu") {
            continue;
        }
        let digits = &lower[3..lower.len() - 4];
        if digits.is_empty() || !digits.chars().all(|character| character.is_ascii_digit()) {
            warning(
                report,
                "map_filename_invalid",
                &format!("O arquivo {name} não corresponde ao padrão Map<ID>.lmu."),
            );
            continue;
        }
        match digits.parse::<u32>() {
            Ok(id) => maps.push(MapFile {
                id,
                original_name: name,
            }),
            Err(_) => warning(
                report,
                "map_id_invalid",
                &format!("O ID do mapa em {name} não é válido."),
            ),
        }
    }
    maps.sort_by_key(|map| map.id);

    for pair in maps.windows(2) {
        if pair[0].id == pair[1].id {
            error(
                report,
                "duplicate_map_file",
                &format!("Há mais de um arquivo LMU para o ID {}.", pair[0].id),
            );
        }
    }
    maps
}

fn parse_map_tree(path: &Path, report: &mut InspectReport) {
    let Some(contents) = read_xml(path, report) else {
        return;
    };
    let Some(document) = parse_document(&contents, path, report) else {
        return;
    };
    parse_map_tree_document(&document, report);
}

fn parse_map_tree_document(document: &roxmltree::Document<'_>, report: &mut InspectReport) {
    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("MapInfo"))
    {
        let Some(id) = node.attribute("id").and_then(parse_id) else {
            error(
                report,
                "map_id_missing",
                "Um MapInfo em RPG_RT.lmt não tem ID válido.",
            );
            continue;
        };
        report.maps.push(MapInfo {
            id,
            name: child_text(node, "name").unwrap_or_default(),
            parent_id: child_text(node, "parent_map").and_then(|value| parse_id(&value)),
            file: None,
        });
    }
}

fn parse_database(path: &Path, report: &mut InspectReport) {
    let Some(contents) = read_xml(path, report) else {
        return;
    };
    let Some(document) = parse_document(&contents, path, report) else {
        return;
    };
    parse_database_document(&document, report);
}

fn parse_database_document(document: &roxmltree::Document<'_>, report: &mut InspectReport) {
    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("Actor"))
    {
        let Some(id) = node.attribute("id").and_then(parse_id) else {
            error(
                report,
                "actor_id_missing",
                "Um ator em RPG_RT.ldb não tem ID válido.",
            );
            continue;
        };
        report.actors.push(ActorInfo {
            id,
            name: child_text(node, "name").unwrap_or_default(),
            character: child_text(node, "character_name"),
            face: child_text(node, "face_name"),
        });
    }
    collect_references(document.root_element(), "RPG_RT.ldb", report);
}

fn parse_map_events(path: &Path, map_id: u32, report: &mut InspectReport) {
    let Some(contents) = read_xml(path, report) else {
        return;
    };
    let Some(document) = parse_document(&contents, path, report) else {
        return;
    };
    parse_map_events_document(&document, map_id, report);
}

fn parse_map_events_document(
    document: &roxmltree::Document<'_>,
    map_id: u32,
    report: &mut InspectReport,
) {
    collect_references(
        document.root_element(),
        &format!("Map{:04}.lmu", map_id),
        report,
    );
    for node in document
        .descendants()
        .filter(|node| node.has_tag_name("Event"))
    {
        let Some(id) = node.attribute("id").and_then(parse_id) else {
            error(
                report,
                "event_id_missing",
                &format!("Um evento no mapa {map_id} não tem ID válido."),
            );
            continue;
        };
        let pages = node
            .descendants()
            .filter(|child| child.has_tag_name("EventPage"))
            .count();
        let commands = node
            .descendants()
            .filter(|child| child.has_tag_name("EventCommand"))
            .count();
        report.events.push(EventInfo {
            map_id,
            id,
            name: child_text(node, "name").unwrap_or_default(),
            x: child_text(node, "x").and_then(|value| value.parse().ok()),
            y: child_text(node, "y").and_then(|value| value.parse().ok()),
            pages,
            commands,
        });
    }
}

fn collect_references(node: roxmltree::Node<'_, '_>, source: &str, report: &mut InspectReport) {
    for element in node.descendants().filter(|node| node.is_element()) {
        let field = element.tag_name().name();
        if field.ends_with("_name")
            && let Some(value) = element
                .text()
                .map(str::trim)
                .filter(|value| !value.is_empty())
        {
            report.references.push(ResourceReference {
                source: source.to_string(),
                field: field.to_string(),
                value: value.to_string(),
            });
        }
    }
}

fn read_xml(path: &Path, report: &mut InspectReport) -> Option<String> {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(_) => {
            error(
                report,
                "converted_file_missing",
                &format!("lcf2xml não produziu {name}."),
            );
            return None;
        }
    };
    if metadata.len() > MAX_INPUT_FILE_BYTES {
        error(
            report,
            "converted_file_too_large",
            &format!("{name} excede o limite de leitura de 256 MiB."),
        );
        return None;
    }
    let contents = match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(_) => {
            error(
                report,
                "xml_encoding_invalid",
                &format!("{name} não está em UTF-8 válido."),
            );
            return None;
        }
    };
    Some(contents)
}

fn parse_document<'a>(
    contents: &'a str,
    path: &Path,
    report: &mut InspectReport,
) -> Option<roxmltree::Document<'a>> {
    roxmltree::Document::parse(contents)
        .map_err(|error_message| {
            error(
                report,
                "xml_invalid",
                &format!(
                    "{} contém XML inválido: {error_message}.",
                    path.file_name().unwrap_or_default().to_string_lossy()
                ),
            );
        })
        .ok()
}

fn child_text(node: roxmltree::Node<'_, '_>, name: &str) -> Option<String> {
    node.children()
        .find(|child| child.is_element() && child.tag_name().name() == name)
        .and_then(|child| child.text())
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn parse_id(value: &str) -> Option<u32> {
    value.parse::<u32>().ok()
}

fn read_ini_title(bytes: &[u8]) -> Result<Option<String>, std::str::Utf8Error> {
    let contents = std::str::from_utf8(bytes)?;
    Ok(contents.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        if key
            .trim()
            .trim_start_matches('\u{feff}')
            .eq_ignore_ascii_case("GameTitle")
        {
            let value = value.trim();
            (!value.is_empty()).then(|| value.to_string())
        } else {
            None
        }
    }))
}

fn find_case_insensitive(root: &Path, expected: &str) -> Option<PathBuf> {
    fs::read_dir(root)
        .ok()?
        .filter_map(Result::ok)
        .find_map(|entry| {
            let file_type = entry.file_type().ok()?;
            (file_type.is_file()
                && entry
                    .file_name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case(expected))
            .then(|| entry.path())
        })
}

fn copy_as(source: &Path, destination: &Path, name: &str) -> std::io::Result<()> {
    fs::copy(source, destination.join(name)).map(|_| ())
}

fn create_temporary_directory() -> Result<TemporaryDirectory, String> {
    let base = env::temp_dir();
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    for attempt in 0..10 {
        let path = base.join(format!(
            "sgd-maker-inspect-{}-{timestamp}-{attempt}",
            std::process::id()
        ));
        match create_private_directory(&path) {
            Ok(()) => return Ok(TemporaryDirectory(path)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.to_string()),
        }
    }
    Err("Não foi possível reservar uma pasta temporária exclusiva.".to_string())
}

fn create_private_directory(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        let mut builder = fs::DirBuilder::new();
        builder.mode(0o700).create(path)
    }
    #[cfg(not(unix))]
    {
        fs::create_dir(path)
    }
}

fn find_program(name: &str) -> Option<PathBuf> {
    let path = expanded_path();
    env::split_paths(&path)
        .map(|directory| directory.join(name))
        .find(|candidate| candidate.is_file())
}

fn expanded_path() -> OsString {
    let mut paths = env::split_paths(&env::var_os("PATH").unwrap_or_default()).collect::<Vec<_>>();
    if let Some(home) = env::var_os("HOME") {
        paths.push(PathBuf::from(&home).join(".cargo/bin"));
        paths.push(PathBuf::from(home).join(".local/bin"));
    }
    env::join_paths(paths).unwrap_or_default()
}

fn expanded_library_path() -> OsString {
    let mut paths = vec![PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/lib")];
    if let Some(existing) = env::var_os("LD_LIBRARY_PATH") {
        paths.extend(env::split_paths(&existing));
    }
    env::join_paths(paths).unwrap_or_default()
}

fn liblcf_version() -> Option<String> {
    let path = find_program("pkg-config")?;
    let pkg_config_path = PathBuf::from(env::var_os("HOME").unwrap_or_default())
        .join(".local/lib/pkgconfig")
        .into_os_string();
    let output = Command::new(path)
        .args(["--modversion", "liblcf"])
        .env("PATH", expanded_path())
        .env("PKG_CONFIG_PATH", pkg_config_path)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn first_line(stderr: &str) -> &str {
    stderr.lines().next().unwrap_or("sem detalhe").trim()
}

fn error(report: &mut InspectReport, code: &'static str, message: &str) {
    report.diagnostics.push(Diagnostic {
        severity: "error",
        code,
        message: message.to_string(),
    });
}

fn warning(report: &mut InspectReport, code: &'static str, message: &str) {
    report.diagnostics.push(Diagnostic {
        severity: "warning",
        code,
        message: message.to_string(),
    });
}

fn print_summary(report: &InspectReport) {
    println!(
        "Projeto: {}",
        report.project_name.as_deref().unwrap_or("(sem título)")
    );
    println!("Estado: {}", report.status);
    println!(
        "Formato: {}; liblcf {}",
        report.engine,
        report.liblcf_version.as_deref().unwrap_or("não detectada")
    );
    println!(
        "Mapas: {}; atores: {}; eventos: {}; referências: {}",
        report.maps.len(),
        report.actors.len(),
        report.events.len(),
        report.references.len()
    );
    for diagnostic in &report.diagnostics {
        println!(
            "{} [{}] {}",
            diagnostic.severity.to_uppercase(),
            diagnostic.code,
            diagnostic.message
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_map_ids_names_and_parent_ids() {
        let xml = r#"<LMT><TreeMap><maps>
            <MapInfo id="0000"><name>Projeto</name><parent_map>0</parent_map></MapInfo>
            <MapInfo id="0007"><name>Floresta São João</name><parent_map>2</parent_map></MapInfo>
        </maps></TreeMap></LMT>"#;
        let document = roxmltree::Document::parse(xml).unwrap();
        let mut report = InspectReport::default();

        parse_map_tree_document(&document, &mut report);

        assert_eq!(report.maps.len(), 2);
        assert_eq!(report.maps[1].id, 7);
        assert_eq!(report.maps[1].name, "Floresta São João");
        assert_eq!(report.maps[1].parent_id, Some(2));
    }

    #[test]
    fn parses_actor_ids_and_resource_references() {
        let xml = r#"<LDB><Database><actors>
            <Actor id="0003"><name>João</name><character_name>Hero1</character_name><face_name>Actor2</face_name></Actor>
        </actors></Database></LDB>"#;
        let document = roxmltree::Document::parse(xml).unwrap();
        let mut report = InspectReport::default();

        parse_database_document(&document, &mut report);

        assert_eq!(report.actors.len(), 1);
        assert_eq!(report.actors[0].id, 3);
        assert_eq!(report.actors[0].name, "João");
        assert_eq!(report.references.len(), 2);
        assert!(
            report
                .references
                .iter()
                .any(|reference| reference.value == "Hero1")
        );
    }

    #[test]
    fn parses_event_pages_commands_positions_and_accented_text() {
        let xml = r#"<LMU><Map><events><Event id="0012">
            <name>Guardiã</name><x>8</x><y>4</y><pages>
                <EventPage id="0001"><event_commands><EventCommand/><EventCommand/></event_commands></EventPage>
                <EventPage id="0002"><event_commands><EventCommand/></event_commands></EventPage>
            </pages>
        </Event></events></Map></LMU>"#;
        let document = roxmltree::Document::parse(xml).unwrap();
        let mut report = InspectReport::default();

        parse_map_events_document(&document, 9, &mut report);

        assert_eq!(report.events.len(), 1);
        assert_eq!(report.events[0].map_id, 9);
        assert_eq!(report.events[0].id, 12);
        assert_eq!(report.events[0].name, "Guardiã");
        assert_eq!((report.events[0].x, report.events[0].y), (Some(8), Some(4)));
        assert_eq!(report.events[0].pages, 2);
        assert_eq!(report.events[0].commands, 3);
    }

    #[test]
    fn reads_utf8_ini_titles_and_rejects_unsupported_encoding() {
        assert_eq!(
            read_ini_title("\u{feff}GameTitle=São João\n".as_bytes()).unwrap(),
            Some("São João".to_string())
        );
        assert!(read_ini_title(b"GameTitle=invalid-\xff").is_err());
    }
}
