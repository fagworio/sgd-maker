mod doctor;
mod inspect;
mod pe_version;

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
        [command, project] if command == "inspect" => inspect::run(project, false),
        [command, project, flag] if command == "inspect" && flag == "--json" => {
            inspect::run(project, true)
        }
        [command, flag, project] if command == "inspect" && flag == "--json" => {
            inspect::run(project, true)
        }
        [flag] if flag == "--version" || flag == "-V" => {
            println!("sgd-maker {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("Uso: sgd-maker <doctor|inspect> [caminho] [--json]");
            ExitCode::from(2)
        }
    }
}
