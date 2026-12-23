//! Why the hero was helpless when she died, for the text of her death
//! (C topten.c `formatkiller`, end.c `fixup_death`).

use nethacked_i18n::Messages;
use nethacked_types::Locale;

use super::{EndHow, Killer};
use crate::world::SimulationWorld;

/// C `end.c death_fixups[]`: a death (`why`) whose while-helpless reason
/// (`exclude`) is replaced by `include`, or removed when `include` is `None`;
/// `unmulti` also clears `multi`, hiding the helplessness altogether.
struct DeathFixup {
    why: EndHow,
    unmulti: bool,
    exclude: &'static str,
    include: Option<&'static str>,
}

const DEATH_FIXUPS: [DeathFixup; 2] = [
    // "petrified by <foo>, while getting stoned"
    DeathFixup {
        why: EndHow::Stoning,
        unmulti: true,
        exclude: "getting stoned",
        include: None,
    },
    // "died of starvation, while fainted from lack of food" sounds silly.
    DeathFixup {
        why: EndHow::Starving,
        unmulti: false,
        exclude: "fainted from lack of food",
        include: Some("fainted"),
    },
];

impl SimulationWorld {
    /// C `gm.multi_reason` while the hero is helpless (C `multi < 0`) once
    /// `fixup_death(how)` has run: the engine's reason (life saving, fainting,
    /// sleep) when it names one, else C's fallback "helpless" (paralysis), else
    /// the dressing the sim tracks. `None` when not helpless or `unmulti` hid it.
    // C: end.c fixup_death
    pub fn helpless_reason(&self, how: EndHow) -> Option<&str> {
        let mut reason = self.multi_reason();
        if let Some(r) = reason {
            if let Some(fix) = DEATH_FIXUPS.iter().find(|f| f.why == how && f.exclude == r) {
                if fix.unmulti {
                    return None;
                }
                reason = fix.include;
            }
        }
        if reason.is_some() {
            return reason;
        }
        if self.hero.afflictions.transient.helpless > 0 {
            return Some("helpless");
        }
        let dressing = self.dressing()?;
        // C: do_wear.c accessory_or_armor_on ("dressing up"), armoroff ("disrobing")
        Some(if dressing.putting_on {
            "dressing up"
        } else {
            "disrobing"
        })
    }

    /// C `formatkiller(buf, siz, how, TRUE)`: the death with what kept the
    /// hero helpless, in at most `siz - 1` characters.
    // C: topten.c formatkiller
    pub fn formatkiller(&self, killer: &Killer, how: EndHow, siz: usize, locale: Locale) -> String {
        let text = killer.text(how, locale);
        let mut death: String = text.chars().take(siz - 1).collect();
        if let Some(reason) = self.helpless_reason(how) {
            // ", while <reason>" if it fits, else ", while helpless" if that does
            let length = death.chars().count();
            let fits = |s: &String| length + s.chars().count() + 1 < siz;
            let suffixes = [reason, "helpless"].map(|why| Messages::while_helpless(why, locale));
            death.extend(suffixes.into_iter().find(fits));
        }
        death
    }
}
