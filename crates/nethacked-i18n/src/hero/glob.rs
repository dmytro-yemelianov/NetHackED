//! The lines of a glob that shrinks (C mkobj.c `shrink_glob`).
use crate::Messages;
use nethacked_types::Locale;

/// What is told of a glob, or of the container it is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobLine {
    /// The glob in the hero's pack.
    Shrinks { gone: bool },
    /// The container in her pack.
    Lighter { becomes: bool, gone: bool },
    /// The glob on the floor; `here`, on the hero's square.
    FadesAway { here: bool },
}

impl Messages {
    /// `name` is C's `Yname2`, before the glob shrank.
    // C: mkobj.c shrink_glob
    pub fn glob_line(name: &str, line: GlobLine, locale: Locale) -> String {
        if locale == Locale::Uk {
            return match line {
                GlobLine::Shrinks { gone: true } => format!("{name}: розчинилося без сліду."),
                GlobLine::Shrinks { gone: false } => format!("{name}: зменшується."),
                GlobLine::Lighter { gone: true, .. } => format!("{name}: стає легше."),
                GlobLine::Lighter { becomes: true, .. } => format!("{name}: стає трохи легше."),
                GlobLine::Lighter { .. } => format!("{name}: здається трохи легшим."),
                GlobLine::FadesAway { .. } => format!("{name}: тане й зникає."),
            };
        }
        match line {
            GlobLine::Shrinks { gone: true } => format!("{name} dissolves completely."),
            GlobLine::Shrinks { gone: false } => format!("{name} shrinks."),
            GlobLine::Lighter { becomes, gone } => {
                let verb = if becomes { "becomes" } else { "seems" };
                let slightly = if gone { "" } else { " slightly" };
                format!("{name} {verb}{slightly} lighter.")
            }
            GlobLine::FadesAway { here } => match name.strip_prefix("The ") {
                Some(glob) if !here => format!("A {glob} fades away."),
                _ => format!("{name} fades away."),
            },
        }
    }
}
