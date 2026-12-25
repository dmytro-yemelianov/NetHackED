//! What a scroll tells as it works: C `read.c` `seffect_*` and `wield.c`
//! `chwepon` of a crysknife, of Magicbane and of too great an enchantment.
//!
//! Not modelled: `hcolor`'s and `hliquid`'s random words when hallucinating
//! (M8).

use nethacked_types::Locale;

use crate::grammar::otense;
use crate::Messages;

/// What a confused reading covers an object with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coating {
    /// "a shimmering golden shield", of a weapon or of most armor.
    Shield,
    /// "a shimmering golden layer", of a shield.
    Layer,
    /// "a mottled black glow", of armor and a cursed scroll.
    BlackGlow,
    /// "a mottled purple glow", of a weapon and a cursed scroll.
    PurpleGlow,
}

/// What the scroll of confuse monster does to the reader's hands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandGlow {
    /// A confused reading of a scroll that is not blessed.
    BeginPurple,
    BeginRed,
    Intensifies,
    /// Of a blessed scroll; `true`: they glowed already.
    Brilliant(bool),
}

/// `seffect_amnesia`'s lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Amnesia {
    /// She hallucinates.
    Released,
    /// Her name is Maud.
    Inward,
    WhoWasMaud,
    ThinkingOfMaud,
}

impl Messages {
    /// C `seffect_enchant_armor`, `seffect_enchant_weapon`: confused, and not
    /// blind.
    pub fn covered_by(who: &str, plural: bool, by: Coating, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let coat = match by {
                    Coating::Shield => "shimmering golden shield",
                    Coating::Layer => "shimmering golden layer",
                    Coating::BlackGlow => "mottled black glow",
                    Coating::PurpleGlow => "mottled purple glow",
                };
                format!("{who} {} covered by a {coat}!", otense(plural, "are"))
            }
            Locale::Uk => {
                let coat = match by {
                    Coating::Shield => "мерехтливий золотий щит",
                    Coating::Layer => "мерехтливий золотий шар",
                    Coating::BlackGlow => "плямисте чорне сяйво",
                    Coating::PurpleGlow => "плямисте пурпурове сяйво",
                };
                format!("{who}: поверхню вкриває {coat}!")
            }
        }
    }

    /// C `seffect_enchant_armor`: confused and blind.
    pub fn feels_warm(who: &str, plural: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} {} warm for a moment.", otense(plural, "feel")),
            Locale::Uk => format!("{who} на мить теплішає."),
        }
    }

    /// C `seffect_enchant_weapon`: confused and blind.
    pub fn your_weapon_feels_warm(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your weapon feels warm for a moment.",
            Locale::Uk => "Ваша зброя на мить теплішає.",
        }
    }

    /// C `seffect_enchant_armor`, `seffect_enchant_weapon`: what was eroded.
    pub fn as_good_as_new(who: &str, plural: bool, blind: bool, locale: Locale) -> String {
        let verb = otense(plural, if blind { "feel" } else { "look" });
        match locale {
            Locale::En => format!("{who} {verb} as good as new!"),
            Locale::Uk => format!("{who}: тепер як нове!"),
        }
    }

    /// C `seffect_enchant_armor` of dragon scales.
    pub fn merges_and_hardens(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} merges and hardens!"),
            Locale::Uk => format!("{who} зростається й твердне!"),
        }
    }

    /// C `seffect_enchant_armor`, `chwepon`: enchanted beyond the safe limit.
    pub fn suddenly_vibrates(who: &str, plural: bool, again: bool, locale: Locale) -> String {
        let how = if again { "again" } else { "unexpectedly" };
        match (locale, again) {
            (Locale::En, _) => format!("{who} suddenly {} {how}.", otense(plural, "vibrate")),
            (Locale::Uk, true) => format!("{who} раптом знову вібрує."),
            (Locale::Uk, false) => format!("{who} раптом несподівано вібрує."),
        }
    }

    /// C `seffect_destroy_armor`: a cursed scroll and cursed armor.
    pub fn vibrates(who: &str, plural: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} {}.", otense(plural, "vibrate")),
            Locale::Uk => format!("{who} вібрує."),
        }
    }

    /// C `seffect_destroy_armor` with no armor on; `bones`: confused.
    pub fn your_skin_itches(bones: bool, locale: Locale) -> &'static str {
        match (locale, bones) {
            (Locale::En, true) => "Your bones itch.",
            (Locale::En, false) => "Your skin itches.",
            (Locale::Uk, true) => "Ваші кістки сверблять.",
            (Locale::Uk, false) => "Ваша шкіра свербить.",
        }
    }

    /// C `seffect_destroy_armor`: `what` is `an(actualoname(sobj))`.
    pub fn this_is(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("This is {what}!"),
            Locale::Uk => format!("Це {what}!"),
        }
    }

    /// C `chwepon`: a worm tooth sharpens, a crysknife dulls.
    pub fn sharper_or_duller(name: &str, fuse: bool, sharper: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let is = if fuse { "fuse, and become" } else { "is" };
                let how = if sharper { "sharper" } else { "duller" };
                format!("Your {name} {is} much {how} now.")
            }
            Locale::Uk => {
                let fused = if fuse {
                    "зливається докупи і "
                } else {
                    ""
                };
                let how = if sharper {
                    "гострішає"
                } else {
                    "тупішає"
                };
                format!("Ваша зброя ({name}) {fused}значно {how}.")
            }
        }
    }

    /// C `chwepon`: an artifact that a cursed scroll cannot harm.
    pub fn faintly_glows_black(who: &str, plural: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} faintly {} black.", otense(plural, "glow")),
            Locale::Uk => format!("{who} ледь світиться чорним."),
        }
    }

    /// C `chwepon` of Magicbane.
    pub fn right_hand_flinches(hand: &str, flinches: bool, locale: Locale) -> String {
        match (locale, flinches) {
            (Locale::En, true) => format!("Your right {hand} flinches!"),
            (Locale::En, false) => format!("Your right {hand} itches!"),
            (Locale::Uk, true) => "Ваша права рука смикається!".into(),
            (Locale::Uk, false) => "Ваша права рука свербить!".into(),
        }
    }

    /// C `seffect_confuse_monster` of one who is not human, or a cursed scroll.
    pub fn feel_confused_now(feel: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{feel} confused."),
            Locale::Uk => "Ви збентежені.".into(),
        }
    }

    /// C `seffect_confuse_monster`: she sees her hands.
    pub fn hands_glow(hands: &str, glow: HandGlow, locale: Locale) -> String {
        match (locale, glow) {
            (Locale::En, HandGlow::BeginPurple) => format!("Your {hands} begin to glow purple."),
            (Locale::En, HandGlow::BeginRed) => format!("Your {hands} begin to glow red."),
            (Locale::En, HandGlow::Intensifies) => {
                format!("The red glow of your {hands} intensifies.")
            }
            (Locale::En, HandGlow::Brilliant(more)) => {
                let a = if more { "an even more" } else { "a" };
                format!("Your {hands} glow {a} brilliant red.")
            }
            (Locale::Uk, HandGlow::BeginPurple) => {
                "Ваші руки починають світитися пурпуровим.".into()
            }
            (Locale::Uk, HandGlow::BeginRed) => "Ваші руки починають світитися червоним.".into(),
            (Locale::Uk, HandGlow::Intensifies) => "Червоне сяйво ваших рук яскравішає.".into(),
            (Locale::Uk, HandGlow::Brilliant(false)) => {
                "Ваші руки світяться яскраво-червоним.".into()
            }
            (Locale::Uk, HandGlow::Brilliant(true)) => {
                "Ваші руки світяться ще яскравішим червоним.".into()
            }
        }
    }

    /// C `seffect_confuse_monster`: she does not see her hands. `how` is what
    /// follows "tingle", or `None` for the confused "begin to tingle".
    pub fn hands_tingle(hands: &str, how: Option<&str>, locale: Locale) -> String {
        match (locale, how) {
            (Locale::En, None) => format!("Your {hands} begin to tingle."),
            (Locale::En, Some(how)) => format!("Your {hands} tingle{how}."),
            (Locale::Uk, None) => "Ваші руки починає поколювати.".into(),
            (Locale::Uk, Some(" even more")) => "Ваші руки поколює ще дужче.".into(),
            (Locale::Uk, Some(" very sharply")) => "Ваші руки дуже різко поколює.".into(),
            (Locale::Uk, Some(" even more sharply")) => "Ваші руки поколює ще різкіше.".into(),
            (Locale::Uk, Some(_)) => "Ваші руки поколює.".into(),
        }
    }

    /// C `seffect_confuse_monster`, blessed and confused.
    pub fn surrounds_your_head(head: &str, unseen: bool, locale: Locale) -> String {
        match (locale, unseen) {
            (Locale::En, true) => format!("A faint buzz surrounds your {head}."),
            (Locale::En, false) => format!("A red glow surrounds your {head}."),
            (Locale::Uk, true) => "Вашу голову оточує слабке дзижчання.".into(),
            (Locale::Uk, false) => "Вашу голову оточує червоне сяйво.".into(),
        }
    }

    /// C `seffect_scare_monster`: `hear` opens it.
    pub fn hear_wailing(hear: &str, wailing: bool, distant: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let what = if wailing {
                    "sad wailing"
                } else {
                    "maniacal laughter"
                };
                let place = if distant {
                    "in the distance"
                } else {
                    "close by"
                };
                format!("{hear} {what} {place}.")
            }
            Locale::Uk => {
                let what = if wailing {
                    "сумне голосіння"
                } else {
                    "маніакальний регіт"
                };
                let place = if distant {
                    "вдалині"
                } else {
                    "поруч"
                };
                format!("{hear} {what} {place}.")
            }
        }
    }

    /// C `seffect_taming` without a result; `seems`: there was someone.
    pub fn nothing_interesting(seems: bool, locale: Locale) -> &'static str {
        match (locale, seems) {
            (Locale::En, true) => "Nothing interesting seems to happen.",
            (Locale::En, false) => "Nothing interesting happens.",
            (Locale::Uk, true) => "Здається, нічого цікавого не стається.",
            (Locale::Uk, false) => "Нічого цікавого не стається.",
        }
    }

    /// C `seffect_taming`; `is`: she saw it, else it "seems" so.
    pub fn neighborhood_is(is: bool, friendlier: bool, locale: Locale) -> &'static str {
        match (locale, is, friendlier) {
            (Locale::En, true, true) => "The neighborhood is friendlier.",
            (Locale::En, true, false) => "The neighborhood is unfriendlier.",
            (Locale::En, false, true) => "The neighborhood seems friendlier.",
            (Locale::En, false, false) => "The neighborhood seems unfriendlier.",
            (Locale::Uk, true, true) => "Довкілля стало привітнішим.",
            (Locale::Uk, true, false) => "Довкілля стало ворожішим.",
            (Locale::Uk, false, true) => "Довкілля здається привітнішим.",
            (Locale::Uk, false, false) => "Довкілля здається ворожішим.",
        }
    }

    /// C `seffect_amnesia`.
    pub fn amnesia(line: Amnesia, locale: Locale) -> &'static str {
        match (locale, line) {
            (Locale::En, Amnesia::Released) => "Your mind releases itself from mundane concerns.",
            (Locale::En, Amnesia::Inward) => {
                "As your mind turns inward on itself, you forget everything else."
            }
            (Locale::En, Amnesia::WhoWasMaud) => "Who was that Maud person anyway?",
            (Locale::En, Amnesia::ThinkingOfMaud) => "Thinking of Maud you forget everything else.",
            (Locale::Uk, Amnesia::Released) => "Ваш розум звільняється від буденних турбот.",
            (Locale::Uk, Amnesia::Inward) => {
                "Ваш розум звертається всередину себе, і ви забуваєте все інше."
            }
            (Locale::Uk, Amnesia::WhoWasMaud) => "А хто така ця Мод?",
            (Locale::Uk, Amnesia::ThinkingOfMaud) => "Думаючи про Мод, ви забуваєте все інше.",
        }
    }

    /// C `seffect_fire` under water; `violently`: she is not confused.
    pub fn water_vaporizes(violently: bool, locale: Locale) -> &'static str {
        match (locale, violently) {
            (Locale::En, false) => "A little water around you vaporizes.",
            (Locale::En, true) => "The water around you vaporizes violently!",
            (Locale::Uk, false) => "Трохи води довкола вас випаровується.",
            (Locale::Uk, true) => "Вода довкола вас бурхливо випаровується!",
        }
    }

    /// C `seffect_fire`, confused, of one who resists fire.
    pub fn pretty_scroll_fire(hands: &str, blind: bool, feel: &str, locale: Locale) -> String {
        match (locale, blind) {
            (Locale::En, false) => format!("Oh, look, what a pretty fire in your {hands}."),
            (Locale::En, true) => format!("{feel} a pleasant warmth in your {hands}."),
            (Locale::Uk, false) => "О, гляньте, який гарний вогонь у ваших руках.".into(),
            (Locale::Uk, true) => "Ви відчуваєте приємне тепло в руках.".into(),
        }
    }

    /// C `seffect_fire`, confused.
    pub fn scroll_burns_hands(hands: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The scroll catches fire and you burn your {hands}."),
            Locale::Uk => "Сувій спалахує, і ви обпікаєте руки.".into(),
        }
    }

    /// C `seffect_fire`, blessed.
    pub fn this_is_a_fire_scroll(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "This is a scroll of fire!",
            Locale::Uk => "Це сувій вогню!",
        }
    }

    /// C `seffect_fire`.
    pub fn tower_of_flame(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The scroll erupts in a tower of flame!",
            Locale::Uk => "Сувій вибухає вогняним стовпом!",
        }
    }
}
