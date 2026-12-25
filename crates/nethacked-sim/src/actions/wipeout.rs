//! C `wipeout_text`: a text that wears away, character by character.

use nethacked_data::RUBOUTS;
use nethacked_types::BUFSZ;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// `engr` with up to `cnt` characters worn. With the seed 0 the characters are drawn;
    /// with another the same arguments give the same text and nothing is drawn, until the
    /// seed itself becomes 0.
    // C: engrave.c wipeout_text
    pub(crate) fn wipeout_text(&mut self, engr: &str, cnt: u32, seed: u32) -> String {
        wear_text(engr, cnt, seed, &mut |n| self.rn2(n))
    }
}

/// [`SimulationWorld::wipeout_text`] with C's `rn2` as `rn2`.
// C: engrave.c wipeout_text
pub(crate) fn wear_text(
    engr: &str,
    cnt: u32,
    mut seed: u32,
    rn2: &mut dyn FnMut(u32) -> u32,
) -> String {
    let mut text: Vec<char> = engr.chars().collect();
    let lth = text.len() as u32;
    let next = |seed: u32| seed.wrapping_mul(31) % (BUFSZ as u32 - 1);
    for _ in 0..if lth == 0 { 0 } else { cnt } {
        // pick next character
        let (nxt, use_rubout) = if seed == 0 {
            (rn2(lth), rn2(4) != 0)
        } else {
            let nxt = seed % lth;
            seed = next(seed);
            (nxt, seed & 3 != 0)
        };
        let s = text[nxt as usize];
        if s == ' ' {
            continue;
        }
        // rub out unreadable & small punctuation marks
        if "?.,'`-|_".contains(s) {
            text[nxt as usize] = ' ';
            continue;
        }
        let rubout = RUBOUTS.iter().find(|(from, _)| use_rubout && *from == s);
        // didn't pick rubout; use '?' for unreadable character
        text[nxt as usize] = rubout.map_or('?', |(_, to)| {
            let ln = to.len() as u32;
            let j = if seed == 0 {
                rn2(ln)
            } else {
                seed = next(seed);
                seed % ln
            };
            to.as_bytes()[j as usize].into()
        });
    }
    // trim trailing spaces
    let worn: String = text.into_iter().collect();
    worn.trim_end_matches(' ').into()
}

#[cfg(test)]
mod tests {
    use crate::world::SimulationWorld;

    #[test]
    fn a_seed_wears_a_text_the_same_way_and_draws_nothing() {
        let mut w = SimulationWorld::new_with_seed(1);
        let before = w.rng.clone();
        // worked by hand from engrave.c:134-179: seed 1 picks the 2nd character and becomes
        // 31, whose low bits ask for a rubout; 'l' has the one substitute '|'
        assert_eq!(w.wipeout_text("Elbereth", 1, 1), "E|bereth");
        assert_eq!(w.wipeout_text("", 5, 1), "");
        assert_eq!(w.wipeout_text("a b  ", 0, 0), "a b");
        assert_eq!(w.rng, before);
    }

    // C: engrave.c:276 wipe_engr_at
    #[test]
    fn a_text_marked_nowipeout_and_a_headstone_never_wear() {
        use nethacked_core::engraving::{Engraving, EngravingMedium as M};
        let mut w = SimulationWorld::new_with_seed(1);
        let here = w.hero_coord();
        for (medium, nowipeout) in [(M::Dust, true), (M::Headstone, false)] {
            let mut text = Engraving::new("Elbereth", medium);
            text.nowipeout = nowipeout;
            w.level.set_engraving(here, text.clone());
            let before = w.rng.clone();
            assert!(w.wipe_engr_at(here, 50, true).is_empty());
            assert_eq!(w.level.get_engraving(here), Some(&text));
            assert_eq!(w.rng, before);
        }
    }
}
