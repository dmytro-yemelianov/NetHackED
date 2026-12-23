//! Batch games of the bots.
//!
//! ```text
//! nethacked-batch play out=DIR [bots=random,survival] [roles=Valkyrie,Wizard]
//!                              [seeds=1..25] [turns=1000] [threads=N]
//! nethacked-batch replay [threads=N] FILE|DIR...
//! ```

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use nethacked_agent::batch::{self, GameSpec, BOTS};
use nethacked_data::roles::RoleId;

const USAGE: &str = "usage: nethacked-batch play out=DIR [bots=A,B] [roles=A,B] [seeds=1..25] \
[turns=1000] [threads=N]\n       nethacked-batch replay [threads=N] FILE|DIR...";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_default();
    let (mut options, mut paths) = (HashMap::new(), Vec::new());
    for arg in args {
        match arg.split_once('=') {
            Some((key, value)) => {
                options.insert(key.to_string(), value.to_string());
            }
            None => paths.push(PathBuf::from(arg)),
        }
    }
    let done = match command.as_str() {
        "play" if paths.is_empty() => play(&mut options),
        "replay" => replay(&mut options, &paths),
        _ => Err(USAGE.into()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

type Options = HashMap<String, String>;

fn number(options: &mut Options, key: &str, default: u64) -> Result<u64, String> {
    let value = options.remove(key);
    value.map_or(Ok(default), |v| {
        v.parse().map_err(|_| format!("{key}={v} is not a number"))
    })
}

fn threads(options: &mut Options) -> Result<usize, String> {
    let threads = number(options, "threads", batch::default_threads() as u64)?;
    Ok(threads.max(1) as usize)
}

/// Refuses an option that no command took.
fn rest(options: &Options) -> Result<(), String> {
    options.keys().next().map_or(Ok(()), |key| {
        Err(format!("unknown option `{key}`\n{USAGE}"))
    })
}

fn role(name: &str) -> Result<RoleId, String> {
    serde_json::from_value(name.into()).map_err(|e| format!("unknown role `{name}`: {e}"))
}

fn seeds(text: &str) -> Result<std::ops::RangeInclusive<u64>, String> {
    let (from, to) = text.split_once("..").unwrap_or((text, text));
    match (from.parse(), to.parse()) {
        (Ok(from), Ok(to)) => Ok(from..=to),
        _ => Err(format!("seeds={text} is not A or A..B")),
    }
}

fn specs(options: &mut Options) -> Result<Vec<GameSpec>, String> {
    let bots = options.remove("bots").unwrap_or_else(|| BOTS.join(","));
    if let Some(bot) = bots.split(',').find(|b| !BOTS.contains(b)) {
        return Err(format!("unknown bot `{bot}`: one of {BOTS:?}"));
    }
    let roles = options.remove("roles");
    let roles = roles.unwrap_or_else(|| "Valkyrie,Wizard".into());
    let roles: Vec<RoleId> = roles.split(',').map(role).collect::<Result<_, _>>()?;
    let seeds = seeds(&options.remove("seeds").unwrap_or_else(|| "1..25".into()))?;
    let max_turns = number(options, "turns", 1000)?;
    let mut specs = Vec::new();
    for seed in seeds {
        for &role in &roles {
            specs.extend(bots.split(',').map(|bot| GameSpec {
                bot: bot.into(),
                role,
                seed,
                max_turns,
            }));
        }
    }
    Ok(specs)
}

fn play(options: &mut Options) -> Result<(), String> {
    let out = options.remove("out").ok_or(USAGE)?;
    let threads = threads(options)?;
    let specs = specs(options)?;
    rest(options)?;
    let start = Instant::now();
    let games = batch::play(&specs, threads, out.as_ref());
    let secs = start.elapsed().as_secs_f64();
    let (mut inputs, mut turns, mut failed) = (0, 0, 0);
    for game in &games {
        match game {
            Ok(game) => {
                inputs += game.footer.inputs;
                turns += game.footer.turns;
                if let Some(panic) = &game.footer.panic {
                    failed += 1;
                    eprintln!("{}: panic: {}", game.path.display(), panic.message);
                }
            }
            Err(e) => {
                failed += 1;
                eprintln!("{e}");
            }
        }
    }
    println!(
        "{} games on {threads} threads in {secs:.2} s: {inputs} inputs, {turns} turns, \
         recordings in {out}",
        games.len()
    );
    match failed {
        0 => Ok(()),
        n => Err(format!("{n} games failed")),
    }
}

/// The recordings named: a directory stands for its `.jsonl` files.
fn recordings(paths: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for path in paths {
        if !path.is_dir() {
            files.push(path.clone());
            continue;
        }
        let named = |e: std::io::Error| format!("{}: {e}", path.display());
        for entry in std::fs::read_dir(path).map_err(named)? {
            let file = entry.map_err(named)?.path();
            if file.extension().is_some_and(|e| e == "jsonl") {
                files.push(file);
            }
        }
    }
    files.sort();
    match files.is_empty() {
        true => Err(format!("no recordings\n{USAGE}")),
        false => Ok(files),
    }
}

fn replay(options: &mut Options, paths: &[PathBuf]) -> Result<(), String> {
    let threads = threads(options)?;
    rest(options)?;
    let files = recordings(paths)?;
    let start = Instant::now();
    let results = batch::replay_files(&files, threads);
    let errors: Vec<&String> = results.iter().filter_map(|r| r.as_ref().err()).collect();
    for error in &errors {
        eprintln!("{error}");
    }
    let secs = start.elapsed().as_secs_f64();
    println!(
        "{} recordings replayed in {secs:.2} s, {} differ",
        files.len(),
        errors.len()
    );
    match errors.len() {
        0 => Ok(()),
        n => Err(format!("{n} recordings did not replay")),
    }
}
