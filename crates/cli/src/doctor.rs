use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const MAX_PE_METADATA_BYTES: u64 = 256 * 1024 * 1024;

struct Check {
    name: &'static str,
    required: bool,
    found: bool,
    detail: String,
}

pub fn run() -> bool {
    let mut checks = Vec::new();
    let search_path = expanded_path();

    for (name, args) in [
        ("rustc", vec!["--version"]),
        ("cargo", vec!["--version"]),
        ("rustfmt", vec!["--version"]),
    ] {
        let resolved = find_program(name, &search_path);
        let (found, detail) = match resolved {
            Some(path) => match run_command(&path, &args, &search_path, None) {
                Ok(output) if output.status.success() => (
                    true,
                    format!("{} ({})", first_line(&output), path.display()),
                ),
                Ok(output) => (false, command_error(&output)),
                Err(error) => (false, error),
            },
            None => (
                false,
                "não encontrado no PATH nem em ~/.cargo/bin".to_string(),
            ),
        };
        checks.push(Check {
            name,
            required: true,
            found,
            detail,
        });
    }

    let cargo = find_program("cargo", &search_path);
    let (found, detail) = match cargo {
        Some(path) => match run_command(&path, &["clippy", "--version"], &search_path, None) {
            Ok(output) if output.status.success() => (true, first_line(&output)),
            Ok(output) => (false, command_error(&output)),
            Err(error) => (false, error),
        },
        None => (false, "cargo não encontrado".to_string()),
    };
    checks.push(Check {
        name: "clippy",
        required: true,
        found,
        detail,
    });

    for name in ["lcf2xml", "lcfstrings"] {
        let (found, detail) = check_lcf_tool(name, &search_path);
        checks.push(Check {
            name,
            required: true,
            found,
            detail,
        });
    }

    let pkg_config = find_program("pkg-config", &search_path);
    let local_pkg_config = local_pkg_config_path();
    let (found, detail) = match pkg_config {
        Some(path) => match run_command(
            &path,
            &["--modversion", "liblcf"],
            &search_path,
            Some(&local_pkg_config),
        ) {
            Ok(output) if output.status.success() => (true, first_line(&output)),
            Ok(output) => (false, command_error(&output)),
            Err(error) => (false, error),
        },
        None => (false, "pkg-config não encontrado".to_string()),
    };
    checks.push(Check {
        name: "liblcf (pkg-config)",
        required: true,
        found,
        detail,
    });

    let editor = find_editor();
    checks.push(Check {
        name: "RPG Maker 2003",
        required: true,
        found: editor.is_some(),
        detail: editor
            .as_ref()
            .map(|path| editor_detail(path, &search_path))
            .unwrap_or_else(|| {
                "rpg2003.exe não encontrado; configure SGD_MAKER_RPG_MAKER_2003".to_string()
            }),
    });

    if let Some(version) = proton_version() {
        checks.push(Check {
            name: "Proton do AppID 362870",
            required: false,
            found: true,
            detail: version,
        });
    } else {
        checks.push(Check {
            name: "Proton do AppID 362870",
            required: false,
            found: false,
            detail: "prefixo Steam não encontrado; o doctor não inicia nem altera o editor"
                .to_string(),
        });
    }

    println!("Diagnóstico local do SGD Maker");
    let mut all_required_found = true;
    for check in checks {
        let status = if check.found {
            "OK"
        } else if check.required {
            all_required_found = false;
            "FALTA"
        } else {
            "OPCIONAL"
        };
        println!("[{status}] {}: {}", check.name, check.detail);
    }
    println!("O doctor não inicia o RPG Maker nem altera projetos ou a instalação Steam.");
    all_required_found
}

fn expanded_path() -> OsString {
    let mut paths = env::split_paths(&env::var_os("PATH").unwrap_or_default()).collect::<Vec<_>>();
    if let Some(home) = env::var_os("HOME") {
        paths.push(PathBuf::from(home).join(".cargo/bin"));
        paths.push(PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/bin"));
    }
    env::join_paths(paths).unwrap_or_default()
}

fn find_program(name: &str, path: &OsString) -> Option<PathBuf> {
    env::split_paths(path)
        .map(|directory| directory.join(name))
        .find(|candidate| candidate.is_file())
}

fn run_command(
    program: &Path,
    args: &[&str],
    path: &OsString,
    pkg_config_path: Option<&OsString>,
) -> Result<Output, String> {
    let mut command = Command::new(program);
    command.args(args).env("PATH", path);
    if let Some(pkg_config_path) = pkg_config_path {
        command.env("PKG_CONFIG_PATH", pkg_config_path);
    }
    command.output().map_err(|error| error.to_string())
}

fn local_pkg_config_path() -> OsString {
    let mut paths =
        vec![PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/lib/pkgconfig")];
    if let Some(existing) = env::var_os("PKG_CONFIG_PATH") {
        paths.extend(env::split_paths(&existing));
    }
    env::join_paths(paths).unwrap_or_default()
}

fn first_line(output: &Output) -> String {
    let text = if output.stdout.is_empty() {
        String::from_utf8_lossy(&output.stderr)
    } else {
        String::from_utf8_lossy(&output.stdout)
    };
    text.lines()
        .next()
        .unwrap_or("sem saída")
        .trim()
        .to_string()
}

fn command_error(output: &Output) -> String {
    let detail = first_line(output);
    if detail.is_empty() {
        format!("processo terminou com {}", output.status)
    } else {
        detail
    }
}

fn check_lcf_tool(name: &str, search_path: &OsString) -> (bool, String) {
    let Some(program) = find_program(name, search_path) else {
        return (
            false,
            "não encontrado no PATH nem em ~/.local/bin".to_string(),
        );
    };

    let args = if name == "lcf2xml" {
        &[][..]
    } else {
        &["--help"][..]
    };
    let output = Command::new(&program)
        .args(args)
        .env("PATH", search_path)
        .env("LD_LIBRARY_PATH", expanded_library_path())
        .output();
    let output = match output {
        Ok(output) => output,
        Err(error) => return (false, format!("{}: {error}", program.display())),
    };

    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let expected_banner = if name == "lcf2xml" {
        "LCF2XML"
    } else {
        "lcfstrings"
    };
    if text.contains(expected_banner) && text.contains("Usage:") {
        (
            true,
            format!("{} ({})", first_line(&output), program.display()),
        )
    } else {
        let detail = if text.trim().is_empty() {
            format!("processo terminou com {}", output.status)
        } else {
            text.lines().next().unwrap_or_default().trim().to_string()
        };
        (false, detail)
    }
}

fn expanded_library_path() -> OsString {
    let mut paths = vec![PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".local/lib")];
    if let Some(existing) = env::var_os("LD_LIBRARY_PATH") {
        paths.extend(env::split_paths(&existing));
    }
    env::join_paths(paths).unwrap_or_default()
}

fn find_editor() -> Option<PathBuf> {
    if let Some(path) = env::var_os("SGD_MAKER_RPG_MAKER_2003") {
        let path = PathBuf::from(path);
        let executable = if path.is_dir() {
            path.join("rpg2003.exe")
        } else {
            path
        };
        if executable.is_file() {
            return Some(executable);
        }
    }

    let home = PathBuf::from(env::var_os("HOME").unwrap_or_default());
    [
        home.join(".local/share/Steam/steamapps/common/RPG Maker 2003/rpg2003.exe"),
        home.join(".steam/steam/steamapps/common/RPG Maker 2003/rpg2003.exe"),
        home.join(".steam/root/steamapps/common/RPG Maker 2003/rpg2003.exe"),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

fn editor_detail(path: &Path, search_path: &OsString) -> String {
    let file = find_program("file", search_path)
        .and_then(|program| Command::new(program).arg(path).output().ok())
        .map(|output| first_line(&output))
        .unwrap_or_else(|| "arquitetura indisponível (comando file não encontrado)".to_string());
    let version = fs::metadata(path)
        .ok()
        .filter(|metadata| metadata.len() <= MAX_PE_METADATA_BYTES)
        .and_then(|_| fs::read(path).ok())
        .and_then(|bytes| sgd_maker_project_core::pe_version::file_version(&bytes))
        .unwrap_or_else(|| "indisponível".to_string());
    format!("{} — {} — FileVersion {}", path.display(), file, version)
}

fn proton_version() -> Option<String> {
    let home = PathBuf::from(env::var_os("HOME").unwrap_or_default());
    let version_file = home.join(".local/share/Steam/steamapps/compatdata/362870/version");
    std::fs::read_to_string(version_file)
        .ok()
        .map(|version| version.trim().to_string())
        .filter(|version| !version.is_empty())
}
