use sgd_md_package::ui_compiler::compile_presentation_json;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

fn main() {
    if let Err(error) = run() {
        eprintln!("sgdp-ui-compile: {error}");
        std::process::exit(2);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let input = PathBuf::from(
        args.next()
            .ok_or("usage: sgdp-ui-compile INPUT.json OUTPUT.sgp")?,
    );
    let output = PathBuf::from(
        args.next()
            .ok_or("usage: sgdp-ui-compile INPUT.json OUTPUT.sgp")?,
    );
    if args.next().is_some() {
        return Err("too many arguments".into());
    }

    let input_path = std::fs::canonicalize(&input)?;
    let source = std::fs::read_to_string(&input_path)?;
    let package = compile_presentation_json(&source)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&output)?;
    if let Err(error) = file.write_all(&package).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(&output);
        return Err(error.into());
    }
    println!("compiled {} bytes to {}", package.len(), output.display());
    Ok(())
}
