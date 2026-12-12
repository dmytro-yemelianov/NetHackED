//! Save files: `<data dir>/save/<name>.ned`, the bytes the engine's `Save`
//! command hands back. The terminal only moves bytes; the engine reads them.

use std::io;
use std::path::{Path, PathBuf};

/// `$XDG_DATA_HOME/nethacked`, else `~/.local/share/nethacked`.
pub(crate) fn data_dir() -> PathBuf {
    data_dir_from(std::env::var_os("XDG_DATA_HOME"), std::env::var_os("HOME"))
}

fn data_dir_from(xdg: Option<std::ffi::OsString>, home: Option<std::ffi::OsString>) -> PathBuf {
    match xdg.filter(|v| !v.is_empty()) {
        Some(xdg) => PathBuf::from(xdg).join("nethacked"),
        None => PathBuf::from(home.unwrap_or_default())
            .join(".local/share")
            .join("nethacked"),
    }
}

/// A hero's name as a file name: letters, digits and `-`, else `_`.
pub(crate) fn safe_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if safe.is_empty() {
        "hero".into()
    } else {
        safe
    }
}

/// The save file of the hero called `name` under `dir`.
pub(crate) fn save_path(dir: &Path, name: &str) -> PathBuf {
    dir.join("save").join(format!("{}.ned", safe_name(name)))
}

/// Write `bytes` to `path`, creating its directory. The bytes go to a file
/// beside it first, so a write that fails halfway leaves an older save whole.
pub(crate) fn write_save(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut part = path.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let written = std::fs::write(&part, bytes).and_then(|()| std::fs::rename(&part, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    #[test]
    fn data_dir_prefers_xdg_then_home() {
        let d = data_dir_from(Some(OsString::from("/x")), Some(OsString::from("/h")));
        assert_eq!(d, PathBuf::from("/x/nethacked"));
        let d = data_dir_from(None, Some(OsString::from("/h")));
        assert_eq!(d, PathBuf::from("/h/.local/share/nethacked"));
        let d = data_dir_from(Some(OsString::new()), Some(OsString::from("/h")));
        assert_eq!(d, PathBuf::from("/h/.local/share/nethacked"));
    }

    #[test]
    fn save_path_is_safe_and_round_trips() {
        let dir = std::env::temp_dir().join(format!("nh-tui-save-{}", std::process::id()));
        let p = save_path(&dir, "a/b c");
        assert_eq!(p, dir.join("save").join("a_b_c.ned"));
        assert_eq!(save_path(&dir, "").file_name().unwrap(), "hero.ned");
        write_save(&p, b"bytes").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"bytes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn engine_save_written_and_restored() {
        use nethacked_agent::{AgentSession, Answer, Command, Reply};
        let mut session = AgentSession::new(7).unwrap();
        let reply = session.command(Command::Save, &[Answer::YesNo('y')]);
        let Reply::Saved { bytes } = reply else {
            panic!("expected Saved");
        };
        let dir = std::env::temp_dir().join(format!("nh-tui-rt-{}", std::process::id()));
        let path = save_path(&dir, "hero");
        write_save(&path, &bytes).unwrap();
        let (_, greeting) = AgentSession::restore(&std::fs::read(&path).unwrap()).unwrap();
        assert!(!greeting.is_empty());
        let refused = AgentSession::restore(b"junk");
        assert!(refused.is_err_and(|m| !m.is_empty()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
