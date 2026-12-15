mod doctor;
mod mcp_preflight;

use sgd_maker_project_core::{inspect, lcf_audit};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    match args.as_slice() {
        [command] if command == "doctor" => {
            if doctor::run() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        [command, mode] if command == "doctor" && mode == "mcp-qa" => {
            if mcp_preflight::run() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        [command, project] if command == "inspect" => inspect::run(project, false),
        [command, project, flag] if command == "inspect" && flag == "--json" => {
            inspect::run(project, true)
        }
        [command, flag, project] if command == "inspect" && flag == "--json" => {
            inspect::run(project, true)
        }
        [command, file] if command == "audit-lcf" => lcf_audit::run(file, false),
        [command, file, flag] if command == "audit-lcf" && flag == "--json" => {
            lcf_audit::run(file, true)
        }
        [command, flag, file] if command == "audit-lcf" && flag == "--json" => {
            lcf_audit::run(file, true)
        }
        [flag] if flag == "--version" || flag == "-V" => {
            println!("sgd-maker {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("Uso: sgd-maker <doctor [mcp-qa]|inspect|audit-lcf> [caminho] [--json]");
            ExitCode::from(2)
        }
    }
}
