use sgd_maker_md_ir::load_ir_from_project;
use std::env;
use std::path::PathBuf;
use std::process;

fn main() {
    let args: Vec<String> = env::args().collect();
    let project_dir = match args.as_slice() {
        [_, flag, dir] if flag == "--project-dir" => PathBuf::from(dir),
        [_, dir] => PathBuf::from(dir),
        _ => {
            eprintln!("Usage: md01_dump_ir --project-dir <RM2K3_PROJECT_DIR>");
            process::exit(2);
        }
    };

    match load_ir_from_project(&project_dir) {
        Ok(bundle) => match serde_json::to_string_pretty(&bundle) {
            Ok(json) => println!("{json}"),
            Err(err) => {
                eprintln!("failed to serialize IR bundle: {err}");
                process::exit(1);
            }
        },
        Err(err) => {
            eprintln!("failed to load IR from {}: {err}", project_dir.display());
            process::exit(1);
        }
    }
}
