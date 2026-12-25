//! The words of the artifacts (artifact.c).

use crate::{ArtiLight, Messages};
use nethacked_types::Locale;

/// What `Sting_effects` tells of the glow; the number is its strength (C
/// `glow_strength`), 0 when blind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glowing {
    /// Blindness was toggled: it goes on.
    Is(usize),
    /// It starts, or changes; `true` for stronger.
    Starts(usize, bool),
    /// It starts, felt by a blind hero.
    Quivers,
    Stops(usize),
}

/// C `glow_verbs[]`.
const GLOW_VERBS: [(&str, &str, &str); 4] = [
    ("quiver", "тремтить", "тремтіти"),
    ("flicker", "мерехтить", "мерехтіти"),
    ("glimmer", "мигоче", "мигтіти"),
    ("gleam", "сяє", "сяяти"),
];

/// C `clr2colorname` of an artifact's `acolor`, given by its data's name.
fn glow_color(color: &str, locale: Locale) -> &'static str {
    match (color, locale) {
        ("bright_blue", Locale::En) => "light blue",
        ("bright_blue", Locale::Uk) => "блакитним",
        ("red", Locale::En) => "red",
        ("red", Locale::Uk) => "червоним",
        _ => "",
    }
}

impl Messages {
    /// C `Sting_effects`: `name` glows because of what is near.
    // C: artifact.c Sting_effects
    pub fn artifact_glows(name: &str, glow: Glowing, color: &str, locale: Locale) -> String {
        let hue = glow_color(color, locale);
        match (locale, glow) {
            (Locale::En, Glowing::Is(n)) => format!("{name} is {}ing.", GLOW_VERBS[n].0),
            (Locale::En, Glowing::Starts(n, up)) => {
                let end = if up { '!' } else { '.' };
                format!("{name} {}s {hue}{end}", GLOW_VERBS[n].0)
            }
            (Locale::En, Glowing::Quivers) => format!("{name} quivers slightly."),
            (Locale::En, Glowing::Stops(n)) => format!("{name} stops {}ing.", GLOW_VERBS[n].0),
            (Locale::Uk, Glowing::Is(n)) => format!("{name} {}.", GLOW_VERBS[n].1),
            (Locale::Uk, Glowing::Starts(n, up)) => {
                let end = if up { '!' } else { '.' };
                format!("{name} {} {hue}{end}", GLOW_VERBS[n].1)
            }
            (Locale::Uk, Glowing::Quivers) => format!("{name} злегка тремтить."),
            (Locale::Uk, Glowing::Stops(n)) => format!("{name} перестає {}.", GLOW_VERBS[n].2),
        }
    }

    /// `doname`'s "gleaming light blue" of a wielded blade that glows.
    // C: objnam.c doname_base
    pub fn glowing_note(strength: usize, color: &str, locale: Locale) -> String {
        let (en, uk, _) = GLOW_VERBS[strength];
        let hue = glow_color(color, locale);
        match locale {
            Locale::En => format!("{en}ing {hue}"),
            Locale::Uk => format!("{uk} {hue}"),
        }
    }

    /// C `make_hallucinated`: a hallucination that Grayswandir hid has ended.
    // C: potion.c make_hallucinated
    pub fn vision_flattens(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your vision seems to flatten for a moment but is normal now.",
            Locale::Uk => "Ваш зір на мить ніби сплющується, та тепер він нормальний.",
        }
    }

    /// `doname`'s "brightly lit" of an artifact light in hand or worn.
    // C: objnam.c doname_base
    pub fn lit_note(light: ArtiLight, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{} lit", light.word(locale)),
            Locale::Uk => format!("{} сяє", light.word(locale)),
        }
    }

    /// C `mkot_trap_warn`: the Master Key next to `ntraps` traps.
    // C: artifact.c mkot_trap_warn
    pub fn key_feels(ntraps: i32, locale: Locale) -> String {
        const HEAT: [(&str, &str); 7] = [
            ("cool", "прохолодний"),
            ("slightly warm", "ледь теплий"),
            ("warm", "теплий"),
            ("very warm", "дуже теплий"),
            ("hot", "гарячий"),
            ("very hot", "дуже гарячий"),
            ("like fire", "як вогонь"),
        ];
        let (en, uk) = HEAT[(ntraps.max(0) as usize).min(HEAT.len() - 1)];
        let end = if ntraps > 3 { '!' } else { '.' };
        match locale {
            Locale::En => format!("The Key feels {en}{end}"),
            Locale::Uk => format!("Ключ на дотик {uk}{end}"),
        }
    }
}
