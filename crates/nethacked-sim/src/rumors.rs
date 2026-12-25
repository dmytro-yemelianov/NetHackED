//! The texts C picks by chance (rumors.c `getrumor`, engrave.c `random_engraving`).

use nethacked_data::rumors::{
    ENGRAVINGS, ENGRAVINGS_SIZE, FALSE_RUMORS, FALSE_RUMORS_SIZE, TRUE_RUMORS, TRUE_RUMORS_SIZE,
};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::grave::{get_rnd_line, MD_PAD_RUMORS};
use crate::world::{say, SimulationWorld};
use nethacked_i18n::MealLine;

/// What a rumor that speaks of its fortune cookie starts with.
const COOKIE_MARKER: &str = "[cookie] ";

impl SimulationWorld {
    /// C `getrumor(truth, rumor_buf, exclude_cookie)`: a rumor, true for 1, false for -1,
    /// either for 0; with `exclude_cookie` none that speaks of its cookie.
    // C: rumors.c getrumor
    pub(crate) fn getrumor(&mut self, truth: i32, exclude_cookie: bool) -> &'static str {
        let mut count = 0;
        loop {
            // input 1, 0, -1; 1 or 2 is a true one, 0 or -1 a false one
            let adjtruth = truth + self.rn2(2) as i32;
            let (lines, size) = match adjtruth {
                1.. => (TRUE_RUMORS, TRUE_RUMORS_SIZE),
                _ => (FALSE_RUMORS, FALSE_RUMORS_SIZE),
            };
            let rumor = get_rnd_line(lines, size, |n| self.rn2(n), MD_PAD_RUMORS);
            let again = count < 50 && exclude_cookie && rumor.starts_with(COOKIE_MARKER);
            count += 1;
            if !again {
                // graffiti of a new level exercise no wisdom
                if !self.in_mklev {
                    self.exercise(Attr::Wis, adjtruth > 0, &mut Vec::new());
                }
                return match exclude_cookie {
                    true => rumor,
                    false => rumor.strip_prefix(COOKIE_MARKER).unwrap_or(rumor),
                };
            }
        }
    }

    /// C `outrumor(truth, BY_COOKIE)`: the paper of a fortune cookie.
    // not modelled: the Oracle's rumor and that of a paper read (M8)
    // C: rumors.c outrumor
    pub(crate) fn outrumor(&mut self, truth: i32, events: &mut Vec<GameEvent>) {
        if self.fainted() {
            return;
        }
        say(events, MealLine::CookieScrap.text(self.locale));
        if self.blind() {
            return say(events, MealLine::PityCannotRead.text(self.locale));
        }
        let line = self.getrumor(truth, false);
        say(events, MealLine::ItReads.text(self.locale));
        say(events, line);
    }

    /// C `random_engraving(outbuf, pristine_copy)`: a rumor or a line of the engravings, with
    /// a quarter of it worn away; and the text as it was.
    // C: engrave.c random_engraving
    pub(crate) fn random_engraving(&mut self) -> (String, &'static str) {
        let mut pristine = "";
        if self.rn2(4) != 0 {
            pristine = self.getrumor(0, true);
        }
        if pristine.is_empty() {
            let rng = |n| self.rn2(n);
            pristine = get_rnd_line(ENGRAVINGS, ENGRAVINGS_SIZE, rng, MD_PAD_RUMORS);
        }
        let worn = self.wipeout_text(pristine, (pristine.len() / 4) as u32, 0);
        (worn, pristine)
    }
}
