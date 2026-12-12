//! The texts of an object that glows, vibrates or evaporates: C `wield.c`
//! `chwepon`, `read.c` `seffect_enchant_armor`, `recharge` and
//! `wand_explode`, `potion.c` `H2Opotion_dip` and `strange_feeling`. `who` is
//! C's `Yobjnam2` or `Yname2` without its verb, `plural` C's `is_plural`.
//!
//! Not modelled: `hcolor`'s random color when hallucinating (M7).

use nethacked_types::{Buc, Locale};

use crate::grammar::otense;
use crate::Messages;

/// How armor shows an enchantment (C `seffect_enchant_armor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmorGlow {
    /// The hero is blind: it vibrates.
    Blind,
    /// It has the color of the glow (C's `same_color`).
    SameColor,
    /// C `NH_SILVER`.
    Silver,
    /// C `NH_BLACK`, of a cursed scroll.
    Black,
}

/// How a wand shows its new charges (C `p_glow1`, `p_glow2`, `p_glow3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RechargeGlow {
    /// `p_glow1`.
    Briefly,
    /// `p_glow2`: the wand is full.
    Blue,
    /// `p_glow3`: a wand of wishing.
    FeeblyBlue,
}

/// C's `xtime`.
fn for_a(moment: bool, locale: Locale) -> &'static str {
    match (locale, moment) {
        (Locale::En, true) => "moment",
        (Locale::En, false) => "while",
        (Locale::Uk, true) => "на мить",
        (Locale::Uk, false) => "якийсь час",
    }
}

impl ArmorGlow {
    /// The verb with its color.
    fn verb(self, plural: bool, locale: Locale) -> String {
        match (locale, self) {
            (Locale::En, Self::Blind) => otense(plural, "vibrate"),
            (Locale::En, Self::SameColor) => otense(plural, "glow"),
            (Locale::En, Self::Silver) => format!("{} silver", otense(plural, "glow")),
            (Locale::En, Self::Black) => format!("{} black", otense(plural, "glow")),
            (Locale::Uk, Self::Blind) => "вібрує".into(),
            (Locale::Uk, Self::SameColor) => "світиться".into(),
            (Locale::Uk, Self::Silver) => "світиться сріблястим".into(),
            (Locale::Uk, Self::Black) => "світиться чорним".into(),
        }
    }
}

impl Messages {
    /// C `nothing_happens` (decl.c).
    pub fn nothing_happens(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Nothing happens.",
            Locale::Uk => "Нічого не відбувається.",
        }
    }

    /// C `strange_feeling` (potion.c) of a beginner, or with no text.
    pub fn strange_feeling(halluc: bool, locale: Locale) -> &'static str {
        match (locale, halluc) {
            (Locale::En, true) => "You have a normal feeling for a moment, then it passes.",
            (Locale::En, false) => "You have a strange feeling for a moment, then it passes.",
            (Locale::Uk, true) => "На мить ви почуваєтеся звичайно, та це минає.",
            (Locale::Uk, false) => "На мить вас охоплює химерне відчуття, та воно минає.",
        }
    }

    /// C `chwepon` (wield.c) without a weapon in hand.
    pub fn your_hands_twitch(itch: bool, locale: Locale) -> &'static str {
        match (locale, itch) {
            (Locale::En, true) => "Your hands itch.",
            (Locale::En, false) => "Your hands twitch.",
            (Locale::Uk, true) => "Ваші руки сверблять.",
            (Locale::Uk, false) => "Ваші руки посмикуються.",
        }
    }

    /// C `chwepon` (wield.c): a blind hero frees a cursed tin opener.
    pub fn your_right_hand_tingles(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your right hand tingles.",
            Locale::Uk => "Ваша права рука поколює.",
        }
    }

    /// C `seffect_enchant_armor` (read.c) with no armor to enchant.
    pub fn your_skin_glows(blind: bool, locale: Locale) -> &'static str {
        match (locale, blind) {
            (Locale::En, false) => "Your skin glows then fades.",
            (Locale::En, true) => "Your skin feels warm for a moment.",
            (Locale::Uk, false) => "Ваша шкіра світиться, а тоді згасає.",
            (Locale::Uk, true) => "На мить вашій шкірі стає тепло.",
        }
    }

    /// C `chwepon` (wield.c) of a cursed tin opener.
    pub fn glows_with_amber_aura(who: &str, plural: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} {} with an amber aura.", otense(plural, "glow")),
            Locale::Uk => format!("{who} світиться бурштиновою аурою."),
        }
    }

    /// C `chwepon` (wield.c:1013): the weapon glows blue, or black as it
    /// loses enchantment; `amount` is the change.
    pub fn weapon_glows(
        who: &str,
        plural: bool,
        raised: bool,
        amount: i32,
        locale: Locale,
    ) -> String {
        let xtime = for_a(amount.abs() == 1, locale);
        match locale {
            Locale::En => {
                let violently = if amount == 0 { "violently " } else { "" };
                let color = if raised { "blue" } else { "black" };
                let glow = otense(plural, "glow");
                format!("{who} {violently}{glow} {color} for a {xtime}.")
            }
            Locale::Uk => {
                let violently = if amount == 0 { "шалено " } else { "" };
                let color = if raised { "синім" } else { "чорним" };
                format!("{who} {xtime} {violently}світиться {color}.")
            }
        }
    }

    /// C `chwepon` (wield.c:1002-1006): too much for the weapon.
    pub fn weapon_evaporates(
        who: &str,
        plural: bool,
        raised: bool,
        blind: bool,
        locale: Locale,
    ) -> String {
        let gone = otense(plural, "evaporate");
        match (locale, blind) {
            (Locale::En, true) => format!("{who} {gone}."),
            (Locale::En, false) => {
                let color = if raised { "blue" } else { "black" };
                let glow = otense(plural, "glow");
                format!("{who} violently {glow} {color} for a while and then {gone}.")
            }
            (Locale::Uk, true) => format!("{who} випаровується."),
            (Locale::Uk, false) => {
                let color = if raised { "синім" } else { "чорним" };
                format!("{who} якийсь час шалено світиться {color}, а тоді випаровується.")
            }
        }
    }

    /// C `seffect_enchant_armor` (read.c:1253); `gain` is the change.
    pub fn armor_glows(
        who: &str,
        plural: bool,
        glow: ArmorGlow,
        gain: i32,
        locale: Locale,
    ) -> String {
        let verb = glow.verb(plural, locale);
        let xtime = for_a(gain.abs() <= 1, locale);
        match (locale, gain) {
            (Locale::En, 0) => format!("{who} violently {verb} for a {xtime}."),
            (Locale::En, _) => format!("{who} {verb} for a {xtime}."),
            (Locale::Uk, 0) => format!("{who} {xtime} шалено {verb}."),
            (Locale::Uk, _) => format!("{who} {xtime} {verb}."),
        }
    }

    /// C `seffect_enchant_armor` (read.c:1181).
    pub fn armor_evaporates(who: &str, plural: bool, glow: ArmorGlow, locale: Locale) -> String {
        let verb = glow.verb(plural, locale);
        match locale {
            Locale::En => {
                let gone = otense(plural, "evaporate");
                format!("{who} violently {verb} for a while, then {gone}.")
            }
            Locale::Uk => format!("{who} якийсь час шалено {verb}, а тоді випаровується."),
        }
    }

    /// C `p_glow1`, `p_glow2`, `p_glow3` (read.c).
    pub fn recharge_glows(
        who: &str,
        plural: bool,
        glow: RechargeGlow,
        blind: bool,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let verb = otense(plural, if blind { "vibrate" } else { "glow" });
                let blue = if blind { "" } else { " blue" };
                match glow {
                    RechargeGlow::Briefly => format!("{who} {verb} briefly."),
                    RechargeGlow::Blue => format!("{who} {verb}{blue} for a moment."),
                    RechargeGlow::FeeblyBlue => format!("{who} {verb} feebly{blue} for a moment."),
                }
            }
            Locale::Uk => {
                let verb = if blind {
                    "вібрує"
                } else {
                    "світиться"
                };
                let blue = if blind { "" } else { " синім" };
                match glow {
                    RechargeGlow::Briefly => format!("{who} коротко {verb}."),
                    RechargeGlow::Blue => format!("{who} на мить {verb}{blue}."),
                    RechargeGlow::FeeblyBlue => format!("{who} на мить слабко {verb}{blue}."),
                }
            }
        }
    }

    /// C `stripspe` (read.c:658): a cursed scroll drains the charges.
    pub fn vibrates_briefly(who: &str, plural: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} {} briefly.", otense(plural, "vibrate")),
            Locale::Uk => format!("{who} коротко вібрує."),
        }
    }

    /// C `wand_explode` (read.c:2452) of a wand charged too often; the text
    /// has no plural.
    pub fn overcharged_wand_explodes(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} vibrates violently and explodes!"),
            Locale::Uk => format!("{who} шалено вібрує й вибухає!"),
        }
    }

    /// C `H2Opotion_dip` (potion.c): the glow of an object whose
    /// curse or blessing changes from `old` to `new`.
    pub fn dipped_glows(
        who: &str,
        plural: bool,
        old: Buc,
        new: Buc,
        locale: Locale,
    ) -> Option<String> {
        let (en, uk) = match (old, new) {
            (_, Buc::Blessed) => ("with a light blue aura", "блакитною аурою"),
            (_, Buc::Cursed) => ("with a black aura", "чорною аурою"),
            (Buc::Cursed, Buc::Uncursed) => ("amber", "бурштиновим"),
            (_, Buc::Uncursed) => ("brown", "коричневим"),
        };
        (old != new).then(|| match locale {
            Locale::En => format!("{who} {} {en}.", otense(plural, "glow")),
            Locale::Uk => format!("{who} світиться {uk}."),
        })
    }
}
