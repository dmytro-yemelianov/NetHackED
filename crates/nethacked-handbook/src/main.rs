//! `nethacked-handbook base --out <dir>` writes the handbook's data.

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: nethacked-handbook base --out <dir>";

fn out_dir(args: &[String]) -> Option<(&str, PathBuf)> {
    match args {
        [command, flag, dir] if flag == "--out" => Some((command, dir.into())),
        _ => None,
    }
}

fn write(dir: &PathBuf, files: Vec<(&str, String)>) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for (name, text) in files {
        std::fs::write(dir.join(name), text)?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(("base", dir)) = out_dir(&args) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    match write(&dir, nethacked_handbook::base_files()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}: {error}", dir.display());
            ExitCode::FAILURE
        }
    }
}
