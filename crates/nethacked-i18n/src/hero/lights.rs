//! The lines of what burns: C timeout.c `burn_object`, `see_lamp_flicker`
//! and `lantern_message`; apply.c `use_lamp`; do_wear.c `Armor_on`. A name
//! in Ukrainian goes without its owner, as [`crate::objnam::yname2`] does.

use nethacked_types::Locale;

use crate::grammar::otense;
use crate::monster_lines::ArtiLight;
use crate::Messages;

/// How the hero sees a light: held by someone (`Yname2` or `Shk_Your`), or
/// on the floor after `You_see`'s opening.
#[derive(Debug, Clone, Copy)]
pub enum LightAt<'a> {
    Held(&'a str),
    Floor(&'a str),
}

/// The candles whose fuel runs low.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candles {
    /// They are the candelabrum's.
    pub menorah: bool,
    pub many: bool,
}

impl Candles {
    /// C's "a candelabrum's ", "some " or "a " of the floor.
    fn some(self) -> &'static str {
        match (self.menorah, self.many) {
            (true, _) => "a candelabrum's ",
            (_, true) => "some ",
            _ => "a ",
        }
    }

    fn uk(self) -> &'static str {
        match (self.menorah, self.many) {
            (true, true) => "свічки канделябра",
            (true, false) => "свічка канделябра",
            (false, true) => "свічки",
            (false, false) => "свічка",
        }
    }

    fn uk_of(self) -> &'static str {
        match (self.menorah, self.many) {
            (true, true) => "свічок канделябра",
            (true, false) => "свічки канделябра",
            (false, true) => "свічок",
            (false, false) => "свічки",
        }
    }
}

impl Messages {
    /// C `see_lamp_flicker`: `name` is `an(xname)` of a lamp on the floor.
    pub fn lamp_flickers(at: LightAt, name: &str, much: bool, locale: Locale) -> String {
        let tailer = if much { " considerably" } else { "" };
        let how = if much { "сильно " } else { "" };
        match (locale, at) {
            (Locale::En, LightAt::Held(who)) => format!("{who} flickers{tailer}."),
            (Locale::En, LightAt::Floor(see)) => format!("{see} {name} flicker{tailer}."),
            (Locale::Uk, LightAt::Held(who)) => format!("{who} {how}блимає."),
            (Locale::Uk, LightAt::Floor(see)) => format!("{see}, як {how}блимає {name}."),
        }
    }

    /// C `lantern_message`: `at` holds the start of the line, "Your" or
    /// "The dwarf's".
    pub fn lantern_dims(at: LightAt, locale: Locale) -> String {
        match (locale, at) {
            (Locale::En, LightAt::Held(whose)) => format!("{whose} lantern is getting dim."),
            (Locale::En, LightAt::Floor(see)) => format!("{see} a lantern getting dim."),
            (Locale::Uk, LightAt::Held(_)) => "Ліхтар тьмяніє.".into(),
            (Locale::Uk, LightAt::Floor(see)) => format!("{see}, як тьмяніє ліхтар."),
        }
    }

    /// C `lantern_message` while the hero hallucinates.
    pub fn no_batteries_yet(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Batteries have not been invented yet.",
            Locale::Uk => "Батарейки ще не винайшли.",
        }
    }

    /// C `burn_object`: burning oil is used up; `whose` ends with its space.
    pub fn oil_burnt_away(at: LightAt, locale: Locale) -> String {
        match (locale, at) {
            (Locale::En, LightAt::Held(whose)) => {
                format!("{whose}potion of oil has burnt away.")
            }
            (Locale::En, LightAt::Floor(see)) => format!("{see} a burning potion of oil go out."),
            (Locale::Uk, LightAt::Held(_)) => "Зілля олії вигоріло.".into(),
            (Locale::Uk, LightAt::Floor(see)) => format!("{see}, як гасне палаюче зілля олії."),
        }
    }

    /// C `burn_object`: an oil lamp has 25 turns of fuel left.
    pub fn lamp_about_to_go_out(at: LightAt, name: &str, locale: Locale) -> String {
        match (locale, at) {
            (Locale::En, LightAt::Held(who)) => format!("{who} seems about to go out."),
            (Locale::En, LightAt::Floor(see)) => format!("{see} {name} about to go out."),
            (Locale::Uk, LightAt::Held(who)) => format!("{who} ось-ось погасне."),
            (Locale::Uk, LightAt::Floor(see)) => format!("{see}: ось-ось погасне {name}."),
        }
    }

    /// C `burn_object`: a lantern has no power left; `whose` ends with its
    /// space.
    pub fn lantern_ran_out(at: LightAt, locale: Locale) -> String {
        match (locale, at) {
            (Locale::En, LightAt::Held(whose)) => {
                format!("{whose}lantern has run out of power.")
            }
            (Locale::En, LightAt::Floor(see)) => format!("{see} a lantern run out of power."),
            (Locale::Uk, LightAt::Held(_)) => "Ліхтар розрядився.".into(),
            (Locale::Uk, LightAt::Floor(see)) => format!("{see}, як розрядився ліхтар."),
        }
    }

    /// C `burn_object`: an oil lamp has no oil left.
    pub fn lamp_gone_out(at: LightAt, name: &str, locale: Locale) -> String {
        match (locale, at) {
            (Locale::En, LightAt::Held(who)) => format!("{who} has gone out."),
            (Locale::En, LightAt::Floor(see)) => format!("{see} {name} go out."),
            (Locale::Uk, LightAt::Held(who)) => format!("{who} гасне."),
            (Locale::Uk, LightAt::Floor(see)) => format!("{see}, як гасне {name}."),
        }
    }

    /// C `burn_object`: 75 turns are left; `whose` ends with its space.
    pub fn candles_get_short(at: LightAt, c: Candles, locale: Locale) -> String {
        match (locale, at) {
            (Locale::En, LightAt::Held(whose)) => {
                let menorah = if c.menorah { "candelabrum's " } else { "" };
                let are = if c.many { "s are" } else { " is" };
                format!("{whose}{menorah}candle{are} getting short.")
            }
            (Locale::En, LightAt::Floor(see)) => {
                let s = if c.many { "s" } else { "" };
                format!("{see} {}candle{s} getting short.", c.some())
            }
            (Locale::Uk, LightAt::Held(_)) => {
                let verb = if c.many {
                    "коротшають"
                } else {
                    "коротшає"
                };
                format!("{} {verb}.", crate::capitalize_first(c.uk()))
            }
            (Locale::Uk, LightAt::Floor(see)) => {
                let verb = if c.many {
                    "коротшають"
                } else {
                    "коротшає"
                };
                format!("{see}, як {verb} {}.", c.uk())
            }
        }
    }

    /// C `burn_object`: 15 turns are left; `whose` ends with its space.
    pub fn candles_flicker_low(at: LightAt, c: Candles, locale: Locale) -> String {
        let (of, s, verb) = match c.many {
            true => ("s'", "s", "flicker"),
            false => ("'s", "", "flickers"),
        };
        match (locale, at) {
            (Locale::En, LightAt::Held(whose)) => {
                let menorah = if c.menorah { "candelabrum's " } else { "" };
                format!("{whose}{menorah}candle{of} flame{s} {verb} low!")
            }
            (Locale::En, LightAt::Floor(see)) => {
                format!("{see} {}candle{of} flame{s} flicker low!", c.some())
            }
            (Locale::Uk, LightAt::Held(_)) => format!("Полум'я {} ледь блимає!", c.uk_of()),
            (Locale::Uk, LightAt::Floor(see)) => {
                format!("{see}, як ледь блимає полум'я {}!", c.uk_of())
            }
        }
    }

    /// C `burn_object`: the candelabrum's candles are gone; `whose` ends
    /// with its space.
    pub fn candelabrum_dies(at: LightAt, many: bool, locale: Locale) -> String {
        let s = if many { "s" } else { "" };
        match (locale, at) {
            (Locale::En, LightAt::Held(whose)) => {
                let die = if many { "s die" } else { " dies" };
                format!("{whose}candelabrum's flame{die}.")
            }
            (Locale::En, LightAt::Floor(see)) => format!("{see} a candelabrum's flame{s} die."),
            (Locale::Uk, LightAt::Held(_)) => "Полум'я канделябра згасає.".into(),
            (Locale::Uk, LightAt::Floor(see)) => format!("{see}, як згасає полум'я канделябра."),
        }
    }

    /// C `burn_object`: candles have burnt down. `name` is `xname` of many,
    /// `an(xname)` of one.
    pub fn candles_consumed(at: LightAt, name: &str, many: bool, locale: Locale) -> String {
        match (locale, at) {
            (Locale::En, LightAt::Held(who)) => {
                format!("{who} {} consumed!", if many { "are" } else { "is" })
            }
            (Locale::En, LightAt::Floor(see)) => {
                let some = if many { "some " } else { "" };
                format!("{see} {some}{name} consumed!")
            }
            (Locale::Uk, LightAt::Held(who)) => format!("{who}: догоріло!"),
            (Locale::Uk, LightAt::Floor(see)) => format!("{see}, як догоряє {name}!"),
        }
    }

    /// C `burn_object`'s post message: the flame of the last candle.
    pub fn candle_flame_dies(shrieks: bool, many: bool, locale: Locale) -> &'static str {
        match (locale, shrieks, many) {
            (Locale::En, true, true) => "They shriek!",
            (Locale::En, true, false) => "It shrieks!",
            (Locale::En, false, true) => "Their flames die.",
            (Locale::En, false, false) => "Its flame dies.",
            (Locale::Uk, true, true) => "Вони верещать!",
            (Locale::Uk, true, false) => "Вона верещить!",
            (Locale::Uk, false, true) => "Їхні вогники гаснуть.",
            (Locale::Uk, false, false) => "Її вогник гасне.",
        }
    }

    /// C `use_lamp`: the lamp without fuel, named by `xname`, or a lantern.
    pub fn lamp_is_empty(lantern: bool, xname: &str, locale: Locale) -> String {
        match (locale, lantern) {
            (Locale::En, true) => "Your lantern is out of power.".into(),
            (Locale::En, false) => format!("This {xname} has no oil."),
            (Locale::Uk, true) => "Ваш ліхтар розряджений.".into(),
            (Locale::Uk, false) => format!("Тут немає олії: {xname}."),
        }
    }

    /// C `use_lamp`: the lamp or `lantern` goes `on` or off; `whose` is
    /// `Shk_Your`, with its space.
    pub fn lamp_is_now(whose: &str, lantern: bool, on: bool, locale: Locale) -> String {
        match (locale, lantern) {
            (Locale::En, _) => {
                let lamp = if lantern { "lantern" } else { "lamp" };
                let how = if on { "on" } else { "off" };
                format!("{whose}{lamp} is now {how}.")
            }
            (Locale::Uk, false) if on => "Лампа тепер горить.".into(),
            (Locale::Uk, false) => "Лампа тепер погашена.".into(),
            (Locale::Uk, true) if on => "Ліхтар тепер увімкнено.".into(),
            (Locale::Uk, true) => "Ліхтар тепер вимкнено.".into(),
        }
    }

    /// C `doname_base` (objnam.c:1412, 1606): the phrase of the slot, whose
    /// closing paren is still `open`, of an artifact light.
    pub(crate) fn shining(open: &str, light: ArtiLight, locale: Locale) -> String {
        let how = light.word(locale);
        match locale {
            Locale::En => format!("{open}, {how} lit)"),
            Locale::Uk => format!("{open}, {how} сяє)"),
        }
    }

    /// C `Armor_on` and `ready_weapon`: `yname2` is an artifact light.
    pub fn begins_to_shine(yname2: &str, plural: bool, light: ArtiLight, locale: Locale) -> String {
        let how = light.word(locale);
        match locale {
            Locale::En => format!("{yname2} {} to shine {how}!", otense(plural, "begin")),
            Locale::Uk => format!("{yname2} починає {how} сяяти!"),
        }
    }

    /// C `snuff_candle`: "Your candelabrum's candles' flames are
    /// extinguished."; `whose` ends with its space.
    pub fn candles_extinguished(whose: &str, menorah: bool, many: bool, locale: Locale) -> String {
        let c = Candles { menorah, many };
        match locale {
            Locale::En => {
                let of = if menorah { "candelabrum's " } else { "" };
                let (s, are) = if many { ("s'", "s are") } else { ("'s", " is") };
                format!("{whose}{of}candle{s} flame{are} extinguished.")
            }
            Locale::Uk => format!("Полум'я {} погашено.", c.uk_of()),
        }
    }

    /// C `snuff_lit`: "Your lamp goes out!" (`Yname2`).
    pub fn light_goes_out(yname2: &str, plural: bool, locale: Locale) -> String {
        match (locale, plural) {
            (Locale::En, _) => format!("{yname2} {} out!", otense(plural, "go")),
            (Locale::Uk, true) => format!("{yname2} гаснуть!"),
            (Locale::Uk, false) => format!("{yname2} гасне!"),
        }
    }

    /// C `splash_lit`: water hits a lit lantern the hero `hears` or `sees`.
    pub fn lantern_crackles(yname2: &str, hears: bool, sees: bool, locale: Locale) -> String {
        let how = match (locale, hears, sees) {
            (Locale::En, true, true) => "crackles and flickers",
            (Locale::En, true, false) => "crackles",
            (Locale::En, false, _) => "flickers",
            (Locale::Uk, true, true) => "тріщить і блимає",
            (Locale::Uk, true, false) => "тріщить",
            (Locale::Uk, false, _) => "блимає",
        };
        format!("{yname2} {how}.")
    }

    /// C `catch_lit`: "Your candle catches light!", or for a blind hero
    /// "feels warm.".
    pub fn catches_light(yname2: &str, plural: bool, blind: bool, locale: Locale) -> String {
        match (locale, blind) {
            (Locale::En, true) => format!("{yname2} {} warm.", otense(plural, "feel")),
            (Locale::En, false) => format!("{yname2} {} light!", otense(plural, "catch")),
            (Locale::Uk, true) => format!("Від цього йде тепло: {yname2}."),
            (Locale::Uk, false) if plural => format!("{yname2} загоряються!"),
            (Locale::Uk, false) => format!("{yname2} загоряється!"),
        }
    }

    /// C `catch_lit`, verbalized: the shopkeeper has the light paid whole.
    pub fn in_addition_to_cost(yname: &str, one: bool, locale: Locale) -> String {
        let itself = if one { "itself" } else { "themselves" };
        let words = match locale {
            Locale::En => {
                format!("That's in addition to the cost of {yname} {itself}, of course.")
            }
            Locale::Uk => format!("Звісно, це на додачу до ціни самого товару: {yname}."),
        };
        Self::verbalize(&words, locale)
    }

    /// C `light_cocktail`, verbalized.
    pub fn potion_cost_too(locale: Locale) -> String {
        let words = match locale {
            Locale::En => "That's in addition to the cost of the potion, of course.",
            Locale::Uk => "Звісно, це на додачу до ціни самого зілля.",
        };
        Self::verbalize(words, locale)
    }

    /// C `light_cocktail`.
    pub fn you_snuff_the_potion(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You snuff the lit potion.",
            Locale::Uk => "Ви гасите палаюче зілля.",
        }
    }

    /// C `light_cocktail`, under water.
    pub fn no_oxygen_for_fire(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "There is not enough oxygen to sustain a fire.",
            Locale::Uk => "Тут замало кисню, щоб підтримати вогонь.",
        }
    }

    /// C `light_cocktail`: `whose` is `shk_your`, with its space.
    pub fn you_light_potion(whose: &str, blind: bool, locale: Locale) -> String {
        match (locale, blind) {
            (Locale::En, true) => format!("You light {whose}potion."),
            (Locale::En, false) => {
                format!("You light {whose}potion.  It gives off a dim light.")
            }
            (Locale::Uk, true) => "Ви підпалюєте зілля.".into(),
            (Locale::Uk, false) => "Ви підпалюєте зілля.  Воно дає тьмяне світло.".into(),
        }
    }

    /// C `peffect_oil`: a form that likes fire drinks burning oil.
    pub fn refreshing_drink(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Ahh, a refreshing drink.",
            Locale::Uk => "Ах, який освіжний напій.",
        }
    }

    /// C `peffect_oil`: `face` is `body_part(FACE)`.
    pub fn you_burn_your_face(face: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You burn your {face}."),
            Locale::Uk => "Ви обпікаєте собі обличчя.".into(),
        }
    }
}
