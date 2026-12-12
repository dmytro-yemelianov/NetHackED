//! What a wish says before the name and in its brackets (objnam.c
//! `readobjnam_preparse`, `readobjnam_parse_charges`).

use nethacked_data::MonGender;

use super::text::{atoi, digits, eq_ci, spaces, starts_ci, strstri};
use super::{TinContents, WishData};
use crate::world::SimulationWorld;

/// C `SPE_LIM` (obj.h:49).
const SPE_LIM: i32 = 99;
/// C `recharge_limit` (objnam.c:4236).
const RECHARGE_LIMIT: i32 = 7;

impl SimulationWorld {
    /// C `readobjnam_preparse(d)`: takes the words before the name off `bp`.
    /// True if there is no text at all; "blessed" alone stays as a name,
    /// because C's words end in a space.
    // C: objnam.c readobjnam_preparse
    pub(super) fn readobjnam_preparse(&mut self, d: &mut WishData, wizard: bool) -> bool {
        let nothing = d.bp().is_empty();
        // after "corpse of", "statue of" and "figurine of" C reads on for a
        // gender, then comes back to this place
        let mut save_bp = None;
        while !d.bp().is_empty() {
            if d.number_prefix() {
                continue;
            }
            if let Some(skipped) = d.of_monster() {
                save_bp = Some(d.bp);
                d.bp += skipped;
                continue;
            }
            let Some(space) = d.bp().iter().position(|&c| c == b' ') else {
                break;
            };
            let word = String::from_utf8_lossy(&d.bp()[..space]).to_ascii_lowercase();
            let len = space + 1;
            if let Some(gender) = gender_word(&word) {
                d.mgend = Some(gender);
                d.skip_gender(len, save_bp.is_some());
            } else if word == "moist" {
                d.wetness = self.rnd(2) as i32; // 1..2
                d.bp += len;
            } else if word == "wet" {
                d.wetness = 3 + self.rn2(3) as i32; // 3..5
                d.bp += len;
            } else if d.state_word(&word, wizard) || d.make_word(&word) || d.size_word(&word) {
                d.bp += len;
            } else if word.starts_with("part") && d.eaten_prefix() {
                d.halfeaten = true;
            } else {
                break;
            }
        }
        d.bp = save_bp.unwrap_or(d.bp);
        nothing
    }
}

/// "female", "male", "neuter".
fn gender_word(word: &str) -> Option<MonGender> {
    Some(match word {
        "female" => MonGender::Female,
        "male" => MonGender::Male,
        "neuter" => MonGender::Neutral,
        _ => return None,
    })
}

impl WishData {
    /// Takes a count ("3 ", once) or an enchantment ("+2 ") off `bp`.
    // C: objnam.c readobjnam_preparse
    fn number_prefix(&mut self) -> bool {
        let first = self.bp()[0];
        if self.cnt == 0 && first.is_ascii_digit() && !eq_ci(self.bp(), "0") {
            self.cnt = atoi(self.bp());
        } else if first == b'+' || first == b'-' {
            self.spesgn = if first == b'+' { 1 } else { -1 };
            self.bp += 1;
            self.spe = atoi(self.bp());
        } else {
            return false;
        }
        self.bp += digits(self.bp());
        self.bp += spaces(self.bp());
        true
    }

    /// How long "corpse of a " is at `bp`, "statue of " and "figurine of "
    /// with it. C's gender hack: "statue of a female gnome ruler" must find
    /// its "female".
    // C: objnam.c readobjnam_preparse
    fn of_monster(&self) -> Option<usize> {
        let bp = self.bp();
        let of = ["corpse of ", "statue of ", "figurine of "];
        let len = of.iter().find(|of| starts_ci(bp, of))?.len();
        let article = ["a ", "an ", "the "];
        let article = article.iter().find(|a| starts_ci(&bp[len..], a));
        Some(len + article.map_or(0, |a| a.len()))
    }

    /// Skips a gender word of `len` bytes, or takes it out of the text when
    /// C comes back to the text before it. C looks for the word in lower case
    /// there, and loops forever on "corpse of a Female gnome".
    // C: objnam.c readobjnam_preparse
    fn skip_gender(&mut self, len: usize, take_out: bool) {
        if take_out {
            let rest = self.bp()[len..].to_vec();
            self.text.put(self.bp, &rest);
        } else {
            self.bp += len;
        }
    }

    /// Articles, the blessing, the state of a lamp, a box or a door.
    // C: objnam.c readobjnam_preparse
    fn state_word(&mut self, word: &str, wizard: bool) -> bool {
        match word {
            "an" | "a" => self.cnt = 1,
            "the" => {}
            "blessed" | "holy" => self.bless(true, false, false),
            "cursed" | "unholy" => self.bless(false, false, true),
            "uncursed" => self.bless(false, true, false),
            "lit" | "burning" => self.islit = true,
            "unlit" | "extinguished" => self.islit = false,
            "unlabeled" | "unlabelled" | "blank" => self.unlabeled = true,
            "trapped" => self.trapped = i32::from(wizard),
            "untrapped" => self.trapped = 2,
            "locked" => {
                (self.locked, self.closed) = (true, true);
                (self.unlocked, self.broken) = (false, false);
                (self.open, self.doorless) = (false, false);
            }
            "unlocked" => {
                (self.unlocked, self.closed) = (true, true);
                (self.locked, self.broken) = (false, false);
                (self.open, self.doorless) = (false, false);
            }
            "broken" => {
                self.broken = true;
                (self.locked, self.unlocked) = (false, false);
                (self.open, self.closed, self.doorless) = (false, false, false);
            }
            "open" => {
                self.open = true;
                (self.closed, self.locked) = (false, false);
                (self.broken, self.doorless) = (false, false);
            }
            "closed" => {
                self.closed = true;
                (self.open, self.locked) = (false, false);
                (self.broken, self.doorless) = (false, false);
            }
            "doorless" => {
                self.doorless = true;
                (self.open, self.closed, self.locked) = (false, false, false);
                (self.unlocked, self.broken) = (false, false);
            }
            "looted" | "disturbed" => self.looted = true,
            _ => return false,
        }
        true
    }

    fn bless(&mut self, blessed: bool, uncursed: bool, iscursed: bool) {
        (self.blessed, self.uncursed, self.iscursed) = (blessed, uncursed, iscursed);
    }

    /// The proofing, the erosion and the other marks on an object.
    // C: objnam.c readobjnam_preparse
    fn make_word(&mut self, word: &str) -> bool {
        match word {
            "rustproof" | "erodeproof" | "corrodeproof" | "fixed" | "fireproof" | "rotproof"
            | "tempered" | "crackproof" => self.erodeproof = true,
            "poisoned" => self.ispoisoned = true,
            "greased" => self.isgreased = true,
            "zombifying" => self.zombify = true,
            "very" => self.very = 1,
            "thoroughly" => self.very = 2,
            "rusty" | "rusted" | "burnt" | "burned" | "cracked" => {
                self.eroded = 1 + std::mem::take(&mut self.very);
            }
            "corroded" | "rotted" => self.eroded2 = 1 + std::mem::take(&mut self.very),
            "historic" => self.ishistoric = true,
            "diluted" => self.isdiluted = true,
            "empty" => self.contents = TinContents::Empty,
            // a later "fake" wins over "real", and no "real" undoes a "fake"
            "real" => self.real = true,
            "fake" => (self.fake, self.real) = (true, false),
            _ => return false,
        }
        true
    }

    /// A glob's size. "small" and "large" may belong to a monster or an
    /// object, so they count only before a glob. "very large" lost its "very"
    /// one word earlier.
    // C: objnam.c readobjnam_preparse
    fn size_word(&mut self, word: &str) -> bool {
        let size = match word {
            "small" => 1,
            "medium" => 2,
            "large" if self.very == 1 => 4,
            "large" => 3,
            _ => return false,
        };
        let rest = &self.bp()[word.len() + 1..];
        let glob = starts_ci(rest, "glob") || strstri(rest, " glob").is_some();
        if size == 2 || glob {
            self.gsize = size;
        }
        size == 2 || glob
    }

    /// Takes "partly eaten " or "partially eaten " off `bp`.
    // C: objnam.c readobjnam_preparse
    fn eaten_prefix(&mut self) -> bool {
        let eaten = ["partly eaten ", "partially eaten "];
        let Some(eaten) = eaten.iter().find(|eaten| starts_ci(self.bp(), eaten)) else {
            return false;
        };
        self.bp += eaten.len();
        true
    }

    /// C `readobjnam_parse_charges(d)`: takes "(0:3)", "(3)" or "(lit)" out
    /// of the text, then holds the enchantment and the recharges to C's caps.
    // C: objnam.c readobjnam_parse_charges
    pub(super) fn readobjnam_parse_charges(&mut self) {
        let bracket = self.bp().iter().rposition(|&c| c == b'(');
        if let Some(at) = bracket.filter(|_| self.bp().len() > 1) {
            self.bracket(self.bp + at);
        }
        if self.spe < 0 {
            self.spesgn = -1; // cheaters get what they deserve
        }
        self.spe = self.spe.saturating_abs().min(SPE_LIM);
        if !(0..=RECHARGE_LIMIT).contains(&self.rechrg) {
            self.rechrg = RECHARGE_LIMIT;
        }
    }

    /// The bracket whose '(' is at `p`. What follows the ')' joins what stands
    /// before; with no ')' the rest of the line is lost.
    // C: objnam.c readobjnam_parse_charges
    fn bracket(&mut self, p: usize) {
        let inside = self.text.at(p + 1).to_vec();
        let spaced = p > self.bp && self.text.at(p - 1).first() == Some(&b' ');
        self.text.cut(if spaced { p - 1 } else { p });
        let close = if starts_ci(&inside, "lit)") {
            self.islit = true;
            3
        } else {
            let mut at = digits(&inside);
            self.spe = atoi(&inside);
            if inside.get(at) == Some(&b':') {
                self.rechrg = self.spe;
                self.spe = atoi(&inside[at + 1..]);
                at += 1 + digits(&inside[at + 1..]);
            }
            if inside.get(at) != Some(&b')') {
                (self.spe, self.rechrg) = (0, 0);
                return;
            }
            self.spesgn = 1;
            at
        };
        let end = self.text.eos(self.bp);
        self.text.put(end, &inside[close + 1..]);
    }
}
