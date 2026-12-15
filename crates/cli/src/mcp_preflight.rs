use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::env;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use toml::Value as TomlValue;

const QA_SERVER: &str = "sgd-maker-r03-qa";
const QA_PLUGIN: &str = "sgd-maker-ai-studio@sgd-maker-local";
const MCP_BINARY: &str = "sgd-maker-mcp";
const QA_AUTOMATIC_TOOLS: [&str; 4] = [
    "change_set_recover",
    "change_set_approve",
    "change_set_apply",
    "change_set_undo",
];

pub fn run() -> bool {
    let report = collect_report();
    let ready = report["overall_status"] == "READY";
    println!(
        "{}",
        serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".into())
    );
    ready
}

fn collect_report() -> Value {
    let config_home = env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".codex")));
    let Some(config_home) = config_home else {
        return unavailable_report("HOME/CODEX_HOME não está definido.");
    };

    let config_path = config_home.join("config.toml");
    let config_bytes = match fs::read(&config_path) {
        Ok(bytes) => bytes,
        Err(error) => return unavailable_report(&format!("config.toml indisponível: {error}")),
    };
    let config_text = match std::str::from_utf8(&config_bytes) {
        Ok(text) => text,
        Err(_) => return unavailable_report("config.toml não está codificado em UTF-8."),
    };
    let config = match config_text.parse::<TomlValue>() {
        Ok(config) => config,
        Err(error) => return unavailable_report(&format!("config.toml inválido: {error}")),
    };

    let server = config
        .get("mcp_servers")
        .and_then(|value| value.get(QA_SERVER));
    let Some(server) = server else {
        return unavailable_report("A conexão QA não está declarada no config.toml.");
    };
    let enabled = server
        .get("enabled")
        .and_then(TomlValue::as_bool)
        .unwrap_or(true);
    let configured_command = server.get("command").and_then(TomlValue::as_str);
    let args = server
        .get("args")
        .and_then(TomlValue::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(TomlValue::as_str)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let configured_project = value_after(&args, "--project");
    let configured_staging = value_after(&args, "--staging-root");
    let configured_write_root = value_after(&args, "--write-root");
    let configured_connection = value_after(&args, "--connection-name").unwrap_or(QA_SERVER);
    let qa_automatic_enabled = args.contains(&"--qa-automatic");
    let qa_automatic_tool_modes = declared_qa_automatic_tool_modes(server);
    let qa_automatic_contract_declared = qa_automatic_contract_declared(server, &args);
    let normal_connection_qa_automatic = config
        .get("mcp_servers")
        .and_then(|servers| servers.get("sgd-maker"))
        .and_then(|normal| normal.get("args"))
        .and_then(TomlValue::as_array)
        .is_some_and(|args| {
            args.iter()
                .any(|arg| arg.as_str() == Some("--qa-automatic"))
        });
    let tool_modes = server
        .get("tools")
        .and_then(TomlValue::as_table)
        .map(|tools| {
            tools
                .iter()
                .map(|(name, config)| {
                    (
                        name.clone(),
                        json!(
                            config
                                .get("approval_mode")
                                .and_then(TomlValue::as_str)
                                .unwrap_or("unspecified")
                        ),
                    )
                })
                .collect::<serde_json::Map<_, _>>()
        })
        .unwrap_or_default();
    let configured_default_approval = server
        .get("default_tools_approval_mode")
        .and_then(TomlValue::as_str)
        .unwrap_or("unspecified");
    let global_approval = config
        .get("approval_policy")
        .and_then(TomlValue::as_str)
        .unwrap_or("unspecified");

    let command_path = configured_command.map(PathBuf::from);
    let command_canonical = command_path
        .as_deref()
        .and_then(|path| fs::canonicalize(path).ok());
    let binary_hash = command_path
        .as_deref()
        .and_then(|path| fs::read(path).ok())
        .map(|bytes| sha256(&bytes));
    let binary_version = command_canonical
        .as_deref()
        .and_then(query_workspace_binary_version)
        .unwrap_or_else(|| "UNVERIFIED".to_owned());
    let process_scan = scan_mcp_processes(
        configured_project,
        configured_connection,
        command_canonical.as_deref(),
        binary_hash.as_deref(),
        qa_automatic_enabled,
    );

    let (plugin, schemas) = inspect_plugin(&config_home);
    let (project, staging) = inspect_qa_project(
        configured_project,
        configured_staging,
        configured_write_root,
    );

    let stale_binary = process_scan
        .get("stale_count")
        .and_then(Value::as_u64)
        .unwrap_or_default()
        > 0;
    let stale_configuration = process_scan
        .get("stale_configuration_count")
        .and_then(Value::as_u64)
        .unwrap_or_default()
        > 0;
    let overall_status = overall_status(stale_binary, stale_configuration);

    json!({
        "schema_version": "sgd-maker-mcp-preflight/1",
        "overall_status": overall_status,
        "connection": QA_SERVER,
        "config": {
            "path": config_path,
            "enabled": enabled,
            "configured_command": configured_command,
            "configured_binary_version": binary_version,
            "configured_binary_sha256": binary_hash,
            "global_approval_policy_configured": global_approval,
            "server_default_tools_approval_mode": configured_default_approval,
            "per_tool_approval_modes": tool_modes,
            "qa_automatic_launch_flag": qa_automatic_enabled,
            "qa_automatic_required_tool_modes": qa_automatic_tool_modes,
            "qa_automatic_contract_declared": qa_automatic_contract_declared,
            "normal_connection_qa_automatic_flag": normal_connection_qa_automatic,
            "effective_host_approval": effective_approval_status(),
            "note": "Valores do arquivo são configuração declarada, não confirmação da política ativa no host Codex. A aprovação efetiva continua UNVERIFIED."
        },
        "mcp_processes": process_scan,
        "plugin": plugin,
        "installed_schemas": schemas,
        "active_catalog": {
            "status": "UNVERIFIED",
            "note": "O doctor é um processo separado e não consulta o catálogo da instância Desktop ativa. O App Server instalado oferece mcpServerStatus/list para a sessão que o atende."
        },
        "transport": {
            "status": "UNVERIFIED",
            "note": "A presença/ausência de processo local não prova o estado do transporte MCP do host."
        },
        "host_config": {
            "status": "UNVERIFIED",
            "note": "O App Server instalado oferece config/mcpServer/reload. Este doctor não está conectado à instância App Server do Desktop e não pode confirmar que ela recarregou a configuração."
        },
        "project": project,
        "staging": staging,
        "status_definitions": {
            "MCP_STALE_BINARY": "Processo do servidor para esta conexão usa executável removido ou hash diferente do arquivo configurado.",
            "MCP_STALE_CONFIGURATION": "Processo do servidor para esta conexão foi iniciado com um modo QA_AUTOMATIC diferente do declarado no config.toml.",
            "MCP_STALE_CATALOG": "Só pode ser concluído com catálogo ativo obtido do host; comparação indisponível nesta execução.",
            "MCP_TRANSPORT_CLOSED": "Só pode ser concluído por estado de transporte do host; processo local isolado não é suficiente.",
            "HOST_CONFIG_STALE": "Só pode ser concluído quando o host informa que não aplicou a revisão atual da configuração.",
            "HOST_APPROVAL_UNVERIFIED": "A política efetiva não foi confirmada pelo host, mesmo que config.toml declare prompt ou approve.",
            "READY": "Exige binário, catálogo, transporte, projeto e política efetiva verificados por evidência atual."
        }
    })
}

fn unavailable_report(reason: &str) -> Value {
    json!({
        "schema_version": "sgd-maker-mcp-preflight/1",
        "overall_status": "HOST_APPROVAL_UNVERIFIED",
        "connection": QA_SERVER,
        "error": reason,
        "active_catalog": {"status": "UNVERIFIED"},
        "transport": {"status": "UNVERIFIED"},
        "host_config": {"status": "UNVERIFIED"},
        "effective_host_approval": effective_approval_status()
    })
}

fn value_after<'a>(args: &'a [&'a str], flag: &str) -> Option<&'a str> {
    args.iter()
        .position(|value| *value == flag)
        .and_then(|index| args.get(index + 1).copied())
}

fn query_workspace_binary_version(configured_binary: &Path) -> Option<String> {
    let workspace_binary =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/release/sgd-maker-mcp");
    let expected = fs::canonicalize(workspace_binary).ok()?;
    if configured_binary != expected {
        return None;
    }
    let output = Command::new(configured_binary)
        .arg("--version")
        .env_clear()
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let version = String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()?
        .trim()
        .to_owned();
    version.starts_with("sgd-maker-mcp ").then_some(version)
}

fn inspect_plugin(config_home: &Path) -> (Value, Value) {
    let plugin_enabled = fs::read_to_string(config_home.join("config.toml"))
        .ok()
        .and_then(|text| text.parse::<TomlValue>().ok())
        .and_then(|config| {
            config
                .get("plugins")
                .and_then(|plugins| plugins.get(QA_PLUGIN))
                .cloned()
        })
        .and_then(|entry| entry.get("enabled").and_then(TomlValue::as_bool))
        .unwrap_or(false);
    let root = config_home.join("plugins/cache/sgd-maker-local/sgd-maker-ai-studio");
    let cache_root = match (
        fs::canonicalize(config_home),
        fs::symlink_metadata(&root),
        fs::canonicalize(&root),
    ) {
        (Ok(config_root), Ok(metadata), Ok(cache_root))
            if !metadata.file_type().is_symlink() && cache_root.starts_with(&config_root) =>
        {
            cache_root
        }
        _ => {
            return (
                json!({"enabled_in_config": plugin_enabled, "status": "NOT_FOUND_OR_UNSAFE_PATH"}),
                json!({"status": "UNVERIFIED"}),
            );
        }
    };
    let Ok(entries) = fs::read_dir(&cache_root) else {
        return (
            json!({"enabled_in_config": plugin_enabled, "status": "NOT_FOUND"}),
            json!({"status": "UNVERIFIED"}),
        );
    };
    let mut versions = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false))
        .collect::<Vec<_>>();
    versions.sort_by_key(|entry| version_key(&entry.file_name().to_string_lossy()));
    let Some(version_dir) = versions.pop() else {
        return (
            json!({"enabled_in_config": plugin_enabled, "status": "NOT_FOUND"}),
            json!({"status": "UNVERIFIED"}),
        );
    };
    let manifest_path = version_dir.path().join("plugin.json");
    let manifest = read_regular_json(&manifest_path, 1024 * 1024);
    let (version, manifest_sha256) = manifest
        .as_deref()
        .and_then(|bytes| {
            serde_json::from_slice::<Value>(bytes)
                .ok()
                .map(|value| (value, bytes))
        })
        .map(|(value, bytes)| {
            (
                value
                    .get("version")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
                    .to_owned(),
                sha256(bytes),
            )
        })
        .unwrap_or(("unknown".to_owned(), String::new()));
    let schema_dir = version_dir.path().join("schemas");
    let mut schema_files = Vec::new();
    if let Ok(files) = fs::read_dir(&schema_dir) {
        for entry in files.flatten() {
            if !entry
                .file_type()
                .map(|kind| kind.is_file())
                .unwrap_or(false)
            {
                continue;
            }
            let path = entry.path();
            if path.extension().and_then(|extension| extension.to_str()) == Some("json") {
                schema_files.push(path);
            }
        }
    }
    schema_files.sort();
    let mut aggregate = Sha256::new();
    let names = schema_files
        .iter()
        .filter_map(|path| {
            let bytes = read_regular_json(path, 4 * 1024 * 1024)?;
            let name = path.file_name()?.to_string_lossy().to_string();
            aggregate.update(name.as_bytes());
            aggregate.update([0]);
            aggregate.update(&bytes);
            Some(name)
        })
        .collect::<Vec<_>>();
    let schemas_hash = format_digest(&aggregate.finalize());
    (
        json!({
            "enabled_in_config": plugin_enabled,
            "installed_version": version,
            "manifest_sha256": manifest_sha256,
            "path": manifest_path,
            "active_version": "UNVERIFIED"
        }),
        json!({"files": names, "aggregate_sha256": schemas_hash, "active_catalog_match": "UNVERIFIED"}),
    )
}

fn inspect_qa_project(
    configured_project: Option<&str>,
    configured_staging: Option<&str>,
    configured_write_root: Option<&str>,
) -> (Value, Value) {
    let Some(project_path) = configured_project else {
        return (
            json!({"status": "NOT_CONFIGURED"}),
            json!({"status": "NOT_CHECKED"}),
        );
    };
    let project_root = match canonical_qa_root(project_path) {
        Ok(root) => root,
        Err(reason) => {
            return (
                json!({"status": "REJECTED", "reason": reason}),
                json!({"status": "NOT_CHECKED"}),
            );
        }
    };
    let session = match sgd_maker_project_core::ProjectSession::open(project_path) {
        Ok(session) => session,
        Err(error) => {
            return (
                json!({"status": "ERROR", "code": error.code, "message": error.message}),
                json!({"status": "NOT_CHECKED"}),
            );
        }
    };
    let project_name = session.project_name().ok().flatten();
    let project = json!({
        "status": "OK",
        "canonical_root": project_root.display().to_string(),
        "name": project_name,
        "project_id": session.project_id(),
        "revision": session.project_revision(),
        "snapshot_consistent": true
    });
    let Some(staging_path) = configured_staging else {
        return (project, json!({"status": "NOT_CONFIGURED"}));
    };
    let staging_root = PathBuf::from(staging_path);
    let write_root_matches = fs::canonicalize(configured_write_root.unwrap_or_default())
        .map(|root| root == project_root)
        .unwrap_or(false);
    let staging_metadata = fs::symlink_metadata(&staging_root);
    if staging_metadata
        .as_ref()
        .map(|metadata| metadata.file_type().is_symlink() || !metadata.is_dir())
        .unwrap_or(true)
    {
        return (
            project,
            json!({"status": "REJECTED", "reason": "staging_root_missing_or_symlink"}),
        );
    }
    let canonical_staging = match fs::canonicalize(&staging_root) {
        Ok(root) => root,
        Err(error) => {
            return (
                project,
                json!({"status": "ERROR", "message": format!("staging root indisponível: {error}")}),
            );
        }
    };
    let qa_root = match canonical_qa_fixtures_root() {
        Ok(root) => root,
        Err(reason) => {
            return (project, json!({"status": "REJECTED", "reason": reason}));
        }
    };
    if !canonical_staging.starts_with(&qa_root) || canonical_staging.starts_with(&project_root) {
        return (
            project,
            json!({"status": "REJECTED", "reason": "staging_root_outside_qa_area_or_inside_project"}),
        );
    }
    if !write_root_matches {
        return (
            project,
            json!({"status": "REJECTED", "reason": "write_root_mismatch"}),
        );
    }
    let bucket = canonical_staging.join(session.project_id().trim_start_matches("sha256:"));
    if let Ok(metadata) = fs::symlink_metadata(&bucket)
        && (metadata.file_type().is_symlink() || !metadata.is_dir())
    {
        return (
            project,
            json!({"status": "REJECTED", "reason": "project_staging_bucket_invalid"}),
        );
    }
    let mut state_counts = serde_json::Map::new();
    let mut transaction_count = 0_u64;
    let mut incomplete_count = 0_u64;
    let mut transactions = Vec::new();
    if let Ok(entries) = fs::read_dir(&bucket) {
        for entry in entries.flatten() {
            if !entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
                continue;
            }
            let directory = entry.path();
            let manifest_path = directory.join("manifest.json");
            let Some(manifest_bytes) = read_regular_json(&manifest_path, 1024 * 1024) else {
                incomplete_count += 1;
                continue;
            };
            let Some(manifest) = serde_json::from_slice::<Value>(&manifest_bytes).ok() else {
                incomplete_count += 1;
                continue;
            };
            let directory_id = entry.file_name().to_string_lossy().to_string();
            let transaction_id = manifest
                .get("transaction_id")
                .and_then(Value::as_str)
                .filter(|id| valid_transaction_id(id));
            if transaction_id != Some(directory_id.as_str())
                || manifest.get("project_id").and_then(Value::as_str) != Some(session.project_id())
            {
                incomplete_count += 1;
                continue;
            }
            transaction_count += 1;
            let state = manifest
                .get("state")
                .and_then(Value::as_str)
                .filter(|state| valid_state_label(state))
                .unwrap_or("unknown");
            bump_count(&mut state_counts, &format!("manifest:{state}"));
            let approval_present = is_regular_file(&directory.join("approval.json"));
            let qa_authorization_present =
                is_regular_file(&directory.join("qa_authorization.json"));
            if approval_present {
                bump_count(&mut state_counts, "approval_present");
            }
            if qa_authorization_present {
                bump_count(&mut state_counts, "qa_automatic_authorization_present");
            }
            let journal_state = read_regular_json(&directory.join("journal.json"), 1024 * 1024)
                .as_deref()
                .and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok())
                .map(|journal| {
                    let state = journal
                        .get("state")
                        .and_then(Value::as_str)
                        .filter(|state| valid_state_label(state))
                        .map(str::to_owned);
                    let authorization_mode = journal
                        .get("authorization_mode")
                        .and_then(Value::as_str)
                        .filter(|mode| matches!(*mode, "human_approval" | "qa_automatic"))
                        .map(str::to_owned);
                    (state, authorization_mode)
                });
            let (journal_state, authorization_mode) = journal_state.unwrap_or((None, None));
            if let Some(state) = journal_state.as_deref() {
                bump_count(&mut state_counts, &format!("journal:{state}"));
            }
            if let Some(mode) = authorization_mode.as_deref() {
                bump_count(&mut state_counts, &format!("authorization_mode:{mode}"));
            }
            transactions.push(json!({
                "transaction_id": transaction_id,
                "manifest_state": state,
                "manifest_sha256": sha256(&manifest_bytes),
                "approval_present": approval_present,
                "qa_authorization_present": qa_authorization_present,
                "authorization_mode": authorization_mode,
                "authorization_receipts_conflict": approval_present && qa_authorization_present,
                "journal_state": journal_state
            }));
        }
    }
    transactions.sort_by(|left, right| {
        left["transaction_id"]
            .as_str()
            .cmp(&right["transaction_id"].as_str())
    });
    (
        project,
        json!({
            "status": "INVENTORIED_READ_ONLY",
            "canonical_root": canonical_staging,
            "authorized_write_root_matches_project": write_root_matches,
            "transaction_count": transaction_count,
            "incomplete_count": incomplete_count,
            "states": state_counts,
            "transactions": transactions,
            "note": "Inventário de nomes/estados; não verifica bundles nem executa recovery."
        }),
    )
}

fn canonical_qa_root(project_path: &str) -> Result<PathBuf, &'static str> {
    let qa_root = canonical_qa_fixtures_root()?;
    let project_root = fs::canonicalize(project_path).map_err(|_| "qa_project_unavailable")?;
    if !project_root.starts_with(&qa_root) {
        return Err("project_outside_qa_fixture_root");
    }
    let marker_path = project_root.join(".sgd-maker-disposable.json");
    let marker = read_regular_json(&marker_path, 4096).ok_or("disposable_marker_invalid")?;
    let marker: Value =
        serde_json::from_slice(&marker).map_err(|_| "disposable_marker_invalid_json")?;
    let valid_format =
        marker.get("format").and_then(Value::as_str) == Some("sgd-maker-disposable-copy-v1");
    let valid_hash = marker
        .get("source_manifest_sha256")
        .and_then(Value::as_str)
        .and_then(|value| value.strip_prefix("sha256:"))
        .map(|digest| digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .unwrap_or(false);
    if !valid_format || !valid_hash {
        return Err("disposable_marker_invalid");
    }
    Ok(project_root)
}

fn canonical_qa_fixtures_root() -> Result<PathBuf, &'static str> {
    let home = env::var_os("HOME").ok_or("home_unavailable")?;
    fs::canonicalize(PathBuf::from(home).join(".local/share/sgd-maker/qa-fixtures"))
        .map_err(|_| "qa_fixture_root_unavailable")
}

fn bump_count(counts: &mut serde_json::Map<String, Value>, key: &str) {
    let count = counts.entry(key.to_owned()).or_insert(json!(0));
    *count = json!(count.as_u64().unwrap_or_default() + 1);
}

fn valid_transaction_id(value: &str) -> bool {
    value.strip_prefix("tx-").is_some_and(|suffix| {
        !suffix.is_empty()
            && suffix.len() <= 64
            && suffix
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    })
}

fn process_matches_connection(process_connection: Option<&str>, expected: &str) -> bool {
    process_connection == Some(expected)
}

fn valid_state_label(value: &str) -> bool {
    matches!(
        value,
        "preparing" | "staged" | "approved" | "applying" | "applied" | "undoing" | "undone"
    )
}

fn read_regular_json(path: &Path, max_bytes: u64) -> Option<Vec<u8>> {
    let path_metadata = fs::symlink_metadata(path).ok()?;
    if path_metadata.file_type().is_symlink()
        || !path_metadata.is_file()
        || path_metadata.len() > max_bytes
    {
        return None;
    }
    let file = File::open(path).ok()?;
    let file_metadata = file.metadata().ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if path_metadata.dev() != file_metadata.dev() || path_metadata.ino() != file_metadata.ino()
        {
            return None;
        }
    }
    if !file_metadata.is_file() || file_metadata.len() > max_bytes {
        return None;
    }
    let mut bytes = Vec::with_capacity(file_metadata.len() as usize);
    file.take(max_bytes + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= max_bytes).then_some(bytes)
}

fn is_regular_file(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|metadata| !metadata.file_type().is_symlink() && metadata.is_file())
        .unwrap_or(false)
}

fn effective_approval_status() -> &'static str {
    "HOST_APPROVAL_UNVERIFIED"
}

fn overall_status(stale_binary: bool, stale_configuration: bool) -> &'static str {
    if stale_binary {
        "MCP_STALE_BINARY"
    } else if stale_configuration {
        "MCP_STALE_CONFIGURATION"
    } else {
        effective_approval_status()
    }
}

fn declared_qa_automatic_tool_modes(server: &TomlValue) -> serde_json::Map<String, Value> {
    QA_AUTOMATIC_TOOLS
        .into_iter()
        .map(|name| {
            let mode = server
                .get("tools")
                .and_then(|tools| tools.get(name))
                .and_then(|tool| tool.get("approval_mode"))
                .and_then(TomlValue::as_str)
                .unwrap_or("unspecified");
            (name.to_owned(), json!(mode))
        })
        .collect()
}

fn qa_automatic_contract_declared(server: &TomlValue, args: &[&str]) -> bool {
    let connection = value_after(args, "--connection-name").unwrap_or(QA_SERVER);
    args.contains(&"--qa-automatic")
        && connection == QA_SERVER
        && declared_qa_automatic_tool_modes(server)
            .values()
            .all(|mode| mode == "approve")
}

fn scan_mcp_processes(
    project: Option<&str>,
    connection: &str,
    configured_binary: Option<&Path>,
    expected_hash: Option<&str>,
    expected_qa_automatic: bool,
) -> Value {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (
            project,
            connection,
            configured_binary,
            expected_hash,
            expected_qa_automatic,
        );
        return json!({"status": "UNSUPPORTED_PLATFORM", "process_count": 0, "stale_count": 0, "stale_configuration_count": 0});
    }
    #[cfg(target_os = "linux")]
    {
        let Some(project) = project else {
            return json!({"status": "NOT_CONFIGURED", "process_count": 0, "stale_count": 0});
        };
        let project = fs::canonicalize(project).unwrap_or_else(|_| PathBuf::from(project));
        let Ok(entries) = fs::read_dir("/proc") else {
            return json!({"status": "UNAVAILABLE", "process_count": 0, "stale_count": 0});
        };
        let mut processes = Vec::new();
        let mut stale_count = 0_u64;
        let mut stale_configuration_count = 0_u64;
        for entry in entries.flatten() {
            let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse::<u32>().ok())
            else {
                continue;
            };
            let proc_dir = entry.path();
            let comm = fs::read_to_string(proc_dir.join("comm")).unwrap_or_default();
            if comm.trim() != MCP_BINARY {
                continue;
            }
            let command_line = fs::read(proc_dir.join("cmdline")).unwrap_or_default();
            let arguments = command_line
                .split(|byte| *byte == 0)
                .filter_map(|part| std::str::from_utf8(part).ok())
                .collect::<Vec<_>>();
            let process_project = value_after(&arguments, "--project");
            let process_connection = value_after(&arguments, "--connection-name");
            let process_qa_automatic = arguments.contains(&"--qa-automatic");
            if process_project
                .map(|path| {
                    fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path)) != project
                })
                .unwrap_or(true)
                || !process_matches_connection(process_connection, connection)
            {
                continue;
            }
            let exe_link = fs::read_link(proc_dir.join("exe")).ok();
            let deleted = exe_link
                .as_ref()
                .map(|path| path.to_string_lossy().ends_with(" (deleted)"))
                .unwrap_or(false);
            let loaded_hash = fs::read(proc_dir.join("exe"))
                .ok()
                .map(|bytes| sha256(&bytes));
            let same_path = match (exe_link.as_deref(), configured_binary) {
                (Some(loaded), Some(configured)) => {
                    Path::new(loaded.to_string_lossy().trim_end_matches(" (deleted)")) == configured
                }
                _ => false,
            };
            let hash_mismatch = expected_hash
                .zip(loaded_hash.as_deref())
                .map(|(expected, loaded)| expected != loaded)
                .unwrap_or(true);
            let stale = deleted || !same_path || hash_mismatch;
            let stale_configuration = process_qa_automatic != expected_qa_automatic;
            if stale {
                stale_count += 1;
            }
            if stale_configuration {
                stale_configuration_count += 1;
            }
            processes.push(json!({
                "pid": pid,
                "executable_path": exe_link,
                "loaded_sha256": loaded_hash,
                "matches_configured_binary": !stale,
                "deleted_inode": deleted,
                "qa_automatic_enabled": process_qa_automatic,
                "matches_declared_qa_automatic": !stale_configuration
            }));
        }
        let status = if stale_count > 0 {
            "MCP_STALE_BINARY"
        } else if stale_configuration_count > 0 {
            "MCP_STALE_CONFIGURATION"
        } else if processes.is_empty() {
            "NO_MATCHING_PROCESS"
        } else {
            "MATCHES_CONFIGURED_BINARY"
        };
        json!({"status": status, "process_count": processes.len(), "stale_count": stale_count, "stale_configuration_count": stale_configuration_count, "processes": processes})
    }
}

fn version_key(value: &str) -> (u64, u64, u64, bool, String) {
    let mut parts = value.splitn(3, '-');
    let numeric = parts.next().unwrap_or_default();
    let suffix = parts.next().unwrap_or_default().to_owned();
    let mut numbers = numeric
        .split('.')
        .filter_map(|part| part.parse::<u64>().ok());
    (
        numbers.next().unwrap_or_default(),
        numbers.next().unwrap_or_default(),
        numbers.next().unwrap_or_default(),
        suffix.is_empty(),
        suffix,
    )
}

fn sha256(bytes: &[u8]) -> String {
    format_digest(&Sha256::digest(bytes))
}

fn format_digest(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_flag_values_without_parsing_other_process_arguments() {
        let args = ["--project", "/qa/root", "--connection-name", QA_SERVER];
        assert_eq!(value_after(&args, "--project"), Some("/qa/root"));
        assert_eq!(value_after(&args, "--connection-name"), Some(QA_SERVER));
        assert_eq!(value_after(&args, "--write-root"), None);
    }

    #[test]
    fn process_without_connection_name_is_not_attributed_to_qa_connection() {
        assert!(process_matches_connection(Some(QA_SERVER), QA_SERVER));
        assert!(!process_matches_connection(None, QA_SERVER));
        assert!(!process_matches_connection(Some("sgd-maker"), QA_SERVER));
    }

    #[test]
    fn compares_plugin_versions_numerically() {
        assert!(version_key("0.3.10") > version_key("0.3.9"));
        assert!(version_key("0.3.7") < version_key("0.3.10"));
    }

    #[test]
    fn configuration_prompt_never_means_host_approval_verified() {
        let config: TomlValue = "[mcp_servers.qa]\ndefault_tools_approval_mode='prompt'"
            .parse()
            .unwrap();
        let declared = config["mcp_servers"]["qa"]["default_tools_approval_mode"].as_str();
        assert_eq!(declared, Some("prompt"));
        assert_eq!(effective_approval_status(), "HOST_APPROVAL_UNVERIFIED");
        assert_eq!(overall_status(false, false), "HOST_APPROVAL_UNVERIFIED");
    }

    #[test]
    fn stale_binary_blocks_ready_status() {
        assert_eq!(overall_status(true, false), "MCP_STALE_BINARY");
    }

    #[test]
    fn qa_automatic_configuration_requires_explicit_flag_and_all_four_approve_modes() {
        let valid: TomlValue = r#"
            [mcp_servers.sgd-maker-r03-qa]
            args = ["--project", "/qa/project", "--connection-name", "sgd-maker-r03-qa", "--qa-automatic"]
            [mcp_servers.sgd-maker-r03-qa.tools.change_set_recover]
            approval_mode = "approve"
            [mcp_servers.sgd-maker-r03-qa.tools.change_set_approve]
            approval_mode = "approve"
            [mcp_servers.sgd-maker-r03-qa.tools.change_set_apply]
            approval_mode = "approve"
            [mcp_servers.sgd-maker-r03-qa.tools.change_set_undo]
            approval_mode = "approve"
        "#
        .parse()
        .unwrap();
        let server = &valid["mcp_servers"][QA_SERVER];
        let args = server["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap())
            .collect::<Vec<_>>();
        assert!(qa_automatic_contract_declared(server, &args));

        let without_flag = args
            .iter()
            .copied()
            .filter(|value| *value != "--qa-automatic")
            .collect::<Vec<_>>();
        assert!(!qa_automatic_contract_declared(server, &without_flag));

        let mut incomplete = valid.clone();
        incomplete["mcp_servers"][QA_SERVER]["tools"]["change_set_apply"]["approval_mode"] =
            TomlValue::String("prompt".to_owned());
        assert!(!qa_automatic_contract_declared(
            &incomplete["mcp_servers"][QA_SERVER],
            &args
        ));
    }

    #[test]
    fn qa_automatic_process_mode_mismatch_is_not_treated_as_host_approval() {
        assert_eq!(overall_status(false, true), "MCP_STALE_CONFIGURATION");
        assert_eq!(effective_approval_status(), "HOST_APPROVAL_UNVERIFIED");
    }

    #[test]
    fn transaction_identifiers_and_states_are_allowlisted() {
        assert!(valid_transaction_id("tx-2fe7763f59d0acafa7f96c43"));
        assert!(!valid_transaction_id("../outside"));
        assert!(valid_state_label("undone"));
        assert!(!valid_state_label("/tmp/private"));
    }

    #[cfg(unix)]
    #[test]
    fn staging_json_reader_rejects_symlinks() {
        use std::os::unix::fs::symlink;
        use std::time::{SystemTime, UNIX_EPOCH};

        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = env::temp_dir().join(format!("sgd-preflight-{}-{unique}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let target = root.join("target.json");
        let link = root.join("manifest.json");
        fs::write(&target, br#"{"state":"staged"}"#).unwrap();
        symlink(&target, &link).unwrap();
        assert!(read_regular_json(&link, 1024).is_none());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn sha256_is_stable_and_lowercase() {
        assert_eq!(
            sha256(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
