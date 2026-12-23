//! `nethacked-handbook base --out <dir>` writes the files made from the
//! tables; `nethacked-handbook ways --seeds <n> --out <dir>` writes
//! `ways.json` from the seeds 1 to n.

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: nethacked-handbook base --out <dir>
       nethacked-handbook ways --seeds <n> --out <dir>";

/// The files a command line asks for, and where to write them.
fn files(args: &[String]) -> Option<(Vec<(&'static str, String)>, PathBuf)> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["base", "--out", dir] => Some((nethacked_handbook::base_files(), dir.into())),
        ["ways", "--seeds", n, "--out", dir] => {
            let count = n.parse().ok().filter(|n| *n > 0)?;
            let text = nethacked_handbook::ways_file(1, count);
            Some((vec![("ways.json", text)], dir.into()))
        }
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
    let Some((files, dir)) = files(&args) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    match write(&dir, files) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}: {error}", dir.display());
            ExitCode::FAILURE
        }
    }
}
