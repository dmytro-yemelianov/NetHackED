//! A grave and what its headstone says (C engrave.c `make_grave`, rumors.c
//! `get_rnd_text`), card H0.

use nethacked_data::epitaphs::{EPITAPHS, FILECHUNKSIZE};
use nethacked_types::{Coord, Tile};

use crate::world::SimulationWorld;

/// C `MD_PAD_RUMORS` (global.h).
pub(crate) const MD_PAD_RUMORS: usize = 60;

/// C `HEADSTONE` (engrave.h).
const HEADSTONE: i32 = 6;

/// C `get_rnd_line(fh, buf, bufsiz, rng, startpos, endpos, padlength)`: the
/// line after the one `rng` lands in, without its padding. `lines` are the
/// file's, without their newlines, `filechunksize` its bytes. A long line is
/// taken only when `rng` lands in its end, so that all are equally likely.
// C: rumors.c get_rnd_line
pub(crate) fn get_rnd_line(
    lines: &'static [&'static str],
    filechunksize: u32,
    mut rng: impl FnMut(u32) -> u32,
    padlength: usize,
) -> &'static str {
    if filechunksize < 1 {
        return "";
    }
    let mut next = 0;
    for _ in 0..10 {
        let mut rest = rng(filechunksize) as usize;
        let mut line = 0;
        // each line has its newline
        while line + 1 < lines.len() && rest > lines[line].len() {
            rest -= lines[line].len() + 1;
            line += 1;
        }
        next = line + 1;
        // the length of the rest of that line, with its newline
        if padlength == 0 || lines[line].len() + 1 - rest <= padlength + 1 {
            break;
        }
    }
    // the end of the file: back to its start
    let text = lines.get(next).unwrap_or(&lines[0]);
    match padlength {
        0 => text,
        _ => text.trim_end_matches('_'), // C unpadline
    }
}

impl SimulationWorld {
    /// C `get_rnd_text(EPITAPHFILE, buf, rn2, MD_PAD_RUMORS)`.
    // C: rumors.c get_rnd_text
    fn rnd_epitaph(&mut self) -> &'static str {
        get_rnd_line(EPITAPHS, FILECHUNKSIZE, |n| self.rn2(n), MD_PAD_RUMORS)
    }

    /// C `make_grave(x, y, str)`: a grave on a floor without a trap; `s` on
    /// its headstone, or a random epitaph.
    // C: engrave.c make_grave
    pub fn make_grave(&mut self, at: Coord, s: Option<&str>) {
        // Can we put a grave here?
        let floor = matches!(self.level.get_tile(at), Tile::Room | Tile::Grave { .. });
        if !floor || self.level.traps.contains_key(&at) {
            return;
        }
        // Make the grave
        let (disturbed, empty) = (false, false);
        if !self.set_levltyp(at, Tile::Grave { disturbed, empty }) {
            return;
        }
        // Engrave the headstone
        self.level.remove_engraving(at);
        let s = match s {
            Some(s) => s,
            None => self.rnd_epitaph(),
        };
        self.make_engr_at(at, s, "", 0, HEADSTONE);
    }
}

#[cfg(test)]
mod tests {
    use super::{get_rnd_line, EPITAPHS, FILECHUNKSIZE};

    /// rumors.c get_rnd_line: the line after the one the draw lands in, the
    /// first after the last; a draw at the start of a line longer than the
    /// padding is drawn again.
    #[test]
    fn a_random_line_follows_the_one_drawn() {
        let line = |draws: &[u32]| {
            let mut draws = draws.iter().copied();
            let got = get_rnd_line(EPITAPHS, FILECHUNKSIZE, |_| draws.next().unwrap(), 60);
            assert_eq!(draws.next(), None, "a draw is left");
            got
        };
        assert_eq!(line(&[0]), "Rest in peace");
        assert_eq!(line(&[59]), "Rest in peace");
        assert_eq!(line(&[60]), "R.I.P.");
        assert_eq!(
            line(&[FILECHUNKSIZE - 1]),
            "No matter where I went, here I am."
        );
        // the 15th line has 67 characters and its newline: 7 bytes too many
        let long = 14 * 60;
        assert_eq!(EPITAPHS[14].len(), 67);
        assert_eq!(line(&[long, long + 6, 0]), "Rest in peace");
        assert_eq!(line(&[long + 7]), EPITAPHS[15]);
    }
}
