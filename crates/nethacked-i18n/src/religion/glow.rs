//! What glows, heals or dries when a god helps (pray.c `fix_curse_trouble`,
//! `fix_worst_trouble`, `pleased`, `water_prayer`).

use crate::grammar::{makeplural, otense, vtense};
use crate::{Locale, Messages};

/// The ring a god frees, named by its hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlowingRing {
    Left,
    Right,
}

/// The glow round the hero (`pleased` cases 2 and 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeroGlow {
    Golden,
    LightBlue,
}

/// Which potions on the altar change (`water_prayer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AltarWater {
    /// C `changed`: how many.
    pub changed: u32,
    /// C `other`: other potions lie there too.
    pub other: bool,
    pub bless: bool,
}

/// C's " and is now as good as new" of a weapon that is mended as it glows.
fn repaired(plural: bool, repair: bool, locale: Locale) -> String {
    match (repair, locale) {
        (false, _) => String::new(),
        (true, Locale::En) => format!(" and {} now as good as new", otense(plural, "are")),
        (true, Locale::Uk) => " і тепер як новий".into(),
    }
}

impl Messages {
    /// C "%s %s." of `Yobjnam2(obj, "softly glow")` in amber; `repair` adds `pleased`'s part.
    pub fn softly_glows_amber(who: &str, plural: bool, repair: bool, locale: Locale) -> String {
        let rest = repaired(plural, repair, locale);
        match locale {
            Locale::En => format!("{who} softly {} amber{rest}.", otense(plural, "glow")),
            Locale::Uk => format!("{who} м'яко світиться бурштиновим{rest}."),
        }
    }

    /// C's `leftglow` and `rightglow`.
    pub fn ring_softly_glows(ring: GlowingRing, locale: Locale) -> &'static str {
        match (locale, ring) {
            (Locale::En, GlowingRing::Left) => "Your left ring softly glows amber.",
            (Locale::En, GlowingRing::Right) => "Your right ring softly glows amber.",
            (Locale::Uk, GlowingRing::Left) => "Ваш лівий перстень м'яко світиться бурштиновим.",
            (Locale::Uk, GlowingRing::Right) => "Ваш правий перстень м'яко світиться бурштиновим.",
        }
    }

    /// C `pleased` case 1 of an uncursed weapon.
    pub fn light_blue_weapon_aura(who: &str, plural: bool, repair: bool, locale: Locale) -> String {
        let rest = repaired(plural, repair, locale);
        match locale {
            Locale::En => {
                let glow = otense(plural, "glow");
                format!("{who} softly {glow} with a light blue aura{rest}.")
            }
            Locale::Uk => format!("{who} м'яко світиться блакитною аурою{rest}."),
        }
    }

    /// C `pleased` case 1 of a blind hero: the god's power over a cursed weapon, or its blessing.
    pub fn god_over_weapon(power: bool, god: &str, weapon: &str, locale: Locale) -> String {
        match (locale, power) {
            (Locale::En, true) => format!("You feel the power of {god} over {weapon}."),
            (Locale::En, false) => format!("You feel the blessing of {god} over {weapon}."),
            (Locale::Uk, true) => format!("Ви відчуваєте силу божества {god} над: {weapon}."),
            (Locale::Uk, false) => {
                format!("Ви відчуваєте благословення божества {god} над: {weapon}.")
            }
        }
    }

    /// C `pleased` case 1: a blessed weapon loses its rust.
    pub fn good_as_new(who: &str, plural: bool, blind: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let verb = otense(plural, if blind { "feel" } else { "look" });
                format!("{who} {verb} as good as new!")
            }
            Locale::Uk if blind => format!("{who} на дотик як новий!"),
            Locale::Uk => format!("{who} має вигляд нового!"),
        }
    }

    /// C `pleased` cases 2 and 4 of a hero who sees.
    pub fn surrounded_by_glow(glow: HeroGlow, locale: Locale) -> &'static str {
        match (locale, glow) {
            (Locale::En, HeroGlow::Golden) => "You are surrounded by a golden glow.",
            (Locale::En, HeroGlow::LightBlue) => "You are surrounded by a light blue aura.",
            (Locale::Uk, HeroGlow::Golden) => "Вас оточує золотаве сяйво.",
            (Locale::Uk, HeroGlow::LightBlue) => "Вас оточує блакитна аура.",
        }
    }

    /// C `pleased` case 4 of a blind hero.
    pub fn feel_the_power_of(god: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You feel the power of {god}."),
            Locale::Uk => format!("Ви відчуваєте силу божества {god}."),
        }
    }

    /// C `fix_worst_trouble` of hunger; `stomach` is her `body_part`.
    pub fn stomach_feels_content(stomach: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your {stomach} feels content."),
            Locale::Uk => "Ваш шлунок вдоволений.".into(),
        }
    }

    /// C `fix_worst_trouble` of a collapsing hero; `much` when she lost over 6 points.
    pub fn feel_stronger(much: bool, locale: Locale) -> &'static str {
        match (locale, much) {
            (Locale::En, true) => "You feel much stronger.",
            (Locale::En, false) => "You feel stronger.",
            (Locale::Uk, true) => "Ви почуваєтеся значно сильнішими.",
            (Locale::Uk, false) => "Ви почуваєтеся сильнішими.",
        }
    }

    /// C `fix_worst_trouble` of blindness: `eyes` is her `body_part(EYE)` and
    /// how many she has; `hears` when her hearing came back too. `None` when
    /// neither was cured.
    pub fn eyes_and_ears(
        eyes: Option<(&str, bool)>,
        hears: bool,
        locale: Locale,
    ) -> Option<String> {
        let eyes = eyes.map(|(eye, one)| match one {
            true => eye.to_owned(),
            false => makeplural(eye),
        });
        Some(match (locale, eyes, hears) {
            (_, None, false) => return None,
            (Locale::En, None, true) => "You can hear again.".into(),
            (Locale::En, Some(eyes), hears) => {
                let feel = vtense(Some(&eyes), "feel");
                let hears = if hears { " and you can hear again" } else { "" };
                format!("Your {eyes} {feel} better{hears}.")
            }
            (Locale::Uk, None, true) => "Ви знову чуєте.".into(),
            (Locale::Uk, Some(_), true) => "Вашим очам краще, і ви знову чуєте.".into(),
            (Locale::Uk, Some(_), false) => "Вашим очам краще.".into(),
        })
    }

    /// C `water_prayer`.
    pub fn altar_water_glows(w: AltarWater, locale: Locale) -> String {
        let many = w.changed > 1;
        match locale {
            Locale::En => {
                let which = match (w.other, many) {
                    (true, true) => "Some of the",
                    (true, false) => "One of the",
                    (false, _) => "The",
                };
                let potions = if w.other || many { "potions" } else { "potion" };
                let glow = if many { "glow" } else { "glows" };
                let hue = if w.bless { "light blue" } else { "black" };
                format!("{which} {potions} on the altar {glow} {hue} for a moment.")
            }
            Locale::Uk => {
                let which = match (w.other, many) {
                    (true, true) => "Деякі із зіль на вівтарі на мить світяться",
                    (true, false) => "Одне із зіль на вівтарі на мить світиться",
                    (false, true) => "Зілля на вівтарі на мить світяться",
                    (false, false) => "Зілля на вівтарі на мить світиться",
                };
                let hue = if w.bless {
                    "блакитним"
                } else {
                    "чорним"
                };
                format!("{which} {hue}.")
            }
        }
    }
}
