//! The lines of the traps the hero and the monsters fall into (M6a, lane
//! pit): the pits and the holes here, the webs, the mines and the boulders,
//! and what holds the hero, each in its own file.

use nethacked_types::Locale;

use crate::hero::ceiling_uk;
use crate::monnam::{a_monnam_cap, mon_nam, monnam_cap, MonsterView};
use crate::{capitalize_first, HeldByPet, Messages};

mod boulder;
mod held;
mod mine;
mod statue;
mod web;

pub use boulder::{Crash, Rumbling};
pub use held::{EdgeWay, HeldIn};
pub use mine::{FootUnder, MonFoot};
pub use statue::Awakes;
pub use web::WebWay;

/// C `a_your[madeby_u]`.
fn a_your(yours: bool) -> &'static str {
    match yours {
        true => "your",
        false => "a",
    }
}

/// `a_your[madeby_u]` before a feminine noun in the accusative, with its space.
fn your_uk(yours: bool) -> &'static str {
    match yours {
        true => "вашу ",
        false => "",
    }
}

/// How the hero comes into a pit (trap.c `trapeffect_pit`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PitFall<'a> {
    /// "and %s fall": she and her steed fall from a mine into its pit.
    WithSteed(&'a str),
    /// "lead %s".
    LeadSteed(&'a str),
    /// The `m` prefix: C's `u_locomotion("lower yourself")`.
    Carefully(&'a str),
    /// From a pit that joins this one.
    Adjacent,
    /// From a pit beside it; whether "between the pits" is said.
    Debris(bool),
    Fall,
    Dive,
    Plunge,
}

/// Why the hero does not fall through a hole (trap.c `fall_through`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DontFall {
    FallIn,
    FitThrough,
    JerkedBack,
}

impl Messages {
    /// C `revive_corpse` (do.c:2226): the zombie `who`, or something she does
    /// not see, leaves its grave.
    pub fn claws_out_of_the_ground(who: Option<&MonsterView>, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let who = who.map_or("Something".into(), |w| a_monnam_cap(w, locale));
                format!("{who} claws itself out of the ground!")
            }
            Locale::Uk => {
                let who = who.map_or("Щось".into(), |w| a_monnam_cap(w, locale));
                format!("{who} видряпується з-під землі!")
            }
        }
    }

    /// C `revive_corpse` (do.c:2231), after `you_hear`.
    pub fn scratching_noises(you_hear: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you_hear} scratching noises."),
            Locale::Uk => format!("{you_hear} шкрябання."),
        }
    }

    /// C `fall_through` (trap.c:624): a trap door or a hole under the hero.
    pub fn hole_under_you(trapdoor: bool, locale: Locale) -> &'static str {
        match (locale, trapdoor) {
            (Locale::En, true) => "A trap door opens up under you!",
            (Locale::En, false) => "There's a gaping hole under you!",
            (Locale::Uk, true) => "Під вами відчиняється люк!",
            (Locale::Uk, false) => "Під вами зяє діра!",
        }
    }

    /// C `fall_through` (trap.c:629): the floor opens.
    pub fn surface_opens_up(surface: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The {surface} opens up under you!"),
            Locale::Uk => "Під вами розверзається провалля!".into(),
        }
    }

    /// C `fall_through` (trap.c:646): `You1(dont_fall)`.
    pub fn dont_fall(why: DontFall, locale: Locale) -> &'static str {
        match (locale, why) {
            (Locale::En, DontFall::FallIn) => "You don't fall in.",
            (Locale::En, DontFall::FitThrough) => "You don't fit through.",
            (_, DontFall::JerkedBack) => Messages::held_by_pet(HeldByPet::Jerked, locale),
            (Locale::Uk, DontFall::FallIn) => "Ви не падаєте.",
            (Locale::Uk, DontFall::FitThrough) => "Ви не пролазите.",
        }
    }

    /// C `fall_through` (trap.c:651).
    pub fn opening_closes_up(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The opening under you closes up.",
            Locale::Uk => "Отвір під вами закривається.",
        }
    }

    /// C `fall_through` (trap.c:660): she goes down of her own will.
    pub fn goes_down_the_hole(flying: bool, trapdoor: bool, locale: Locale) -> String {
        let how = match (locale, flying) {
            (Locale::En, true) => "You swoop down",
            (Locale::En, false) => "You deliberately drop down",
            (Locale::Uk, true) => "Ви пірнаєте вниз",
            (Locale::Uk, false) => "Ви навмисно стрибаєте вниз",
        };
        let whither = match (locale, trapdoor) {
            (Locale::En, true) => "through the trap door",
            (Locale::En, false) => "into the gaping hole",
            (Locale::Uk, true) => "крізь люк",
            (Locale::Uk, false) => "у зяючу діру",
        };
        format!("{how} {whither}!")
    }

    /// C `fall_through` (trap.c:687): `dist` levels at once.
    pub fn down_a_shaft(flying: bool, dist: i32, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "You {} down a {}{}shaft!",
                if flying { "fly" } else { "fall" },
                if dist > 3 { "very " } else { "" },
                if dist > 2 { "deep " } else { "" }
            ),
            Locale::Uk => format!(
                "Ви {} {}{}шахтою!",
                if flying {
                    "летите вниз"
                } else {
                    "падаєте"
                },
                if dist > 3 { "дуже " } else { "" },
                if dist > 2 { "глибокою " } else { "" }
            ),
        }
    }

    /// C `fall_through` (trap.c:693): said on the level below.
    pub fn hole_above_closes(ceiling: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The hole in the {ceiling} above you closes up."),
            Locale::Uk => format!("Діра крізь {} над вами закривається.", ceiling_uk(ceiling)),
        }
    }

    /// C `trapeffect_pit` (trap.c:1859): `You_see`'s opening `you_see`, for
    /// a hero who clings to the ceiling.
    pub fn pit_below(you_see: &str, yours: bool, spiked: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "{you_see} {} {}pit below you.",
                a_your(yours),
                if spiked { "spiked " } else { "" }
            ),
            Locale::Uk => format!(
                "{you_see} під собою {}яму{}.",
                your_uk(yours),
                if spiked { " з шипами" } else { "" }
            ),
        }
    }

    /// C `trapeffect_pit` (trap.c:1862).
    pub fn pit_opens_up(yours: bool, spiked: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "{} pit {}opens up under you!",
                if yours { "Your" } else { "A" },
                if spiked { "full of spikes " } else { "" }
            ),
            Locale::Uk => format!(
                "Під вами розкривається {}яма{}!",
                if yours { "ваша " } else { "" },
                if spiked {
                    ", повна шипів"
                } else {
                    ""
                }
            ),
        }
    }

    /// C `trapeffect_pit` (trap.c:1864).
    pub fn you_dont_fall_in(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You don't fall in!",
            Locale::Uk => "Ви не падаєте в неї!",
        }
    }

    /// C `trapeffect_pit` (trap.c:1868-1898): how she comes into the pit.
    pub fn into_the_pit(how: PitFall<'_>, yours: bool, locale: Locale) -> String {
        let verb = match how {
            PitFall::Carefully(verb) => {
                return match locale {
                    Locale::En => format!("You carefully {verb} into the pit."),
                    Locale::Uk => "Ви обережно спускаєтеся в яму.".into(),
                }
            }
            PitFall::Adjacent => {
                return match locale {
                    Locale::En => "You move into an adjacent pit.".into(),
                    Locale::Uk => "Ви переходите в сусідню яму.".into(),
                }
            }
            PitFall::Debris(between) => {
                return match (locale, between) {
                    (Locale::En, true) => "You stumble over debris between the pits.".into(),
                    (Locale::En, false) => "You stumble over debris.".into(),
                    (Locale::Uk, true) => "Ви спотикаєтеся об уламки між ямами.".into(),
                    (Locale::Uk, false) => "Ви спотикаєтеся об уламки.".into(),
                }
            }
            PitFall::WithSteed(steed) => match locale {
                Locale::En => format!("and {steed} fall"),
                Locale::Uk => format!("і {steed} падаєте"),
            },
            PitFall::LeadSteed(steed) => match locale {
                Locale::En => format!("lead {steed}"),
                Locale::Uk => format!("разом із вашим скакуном ({steed}) потрапляєте"),
            },
            PitFall::Fall => pick(locale, "fall", "падаєте"),
            PitFall::Dive => pick(locale, "dive", "пірнаєте"),
            PitFall::Plunge => pick(locale, "plunge", "кидаєтеся"),
        };
        match locale {
            Locale::En => format!("You {verb} into {} pit!", a_your(yours)),
            Locale::Uk => format!("Ви {verb} у {}яму!", your_uk(yours)),
        }
    }

    /// C `trapeffect_pit` (trap.c:1896): a Ranger in the pits of her quest.
    pub fn it_has_a_bottom(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Fortunately it has a bottom after all...",
            Locale::Uk => "На щастя, дно в неї таки є...",
        }
    }

    /// C `trapeffect_pit` (trap.c:1905, 1996): a pit viper or a pit fiend.
    pub fn how_pitiful(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "How pitiful.  Isn't that the pits?",
            Locale::Uk => "Яка ганьба.  Далі вже нема куди падати, правда?",
        }
    }

    /// C `trapeffect_pit` (trap.c:1908): `shoes` is `Yname2(uarmf)`.
    pub fn shoes_protect_from_spikes(shoes: &str, locale: Locale) -> String {
        let shoes = capitalize_first(shoes);
        match locale {
            Locale::En => format!("{shoes} protects you from the sharp iron spikes."),
            Locale::Uk => format!("{shoes}: захист від гострих залізних шипів."),
        }
    }

    /// C `trapeffect_pit` (trap.c:1911-1921): the hero or her `steed` on the
    /// spikes; `step` from a pit that joins this one.
    pub fn on_iron_spikes(steed: Option<&str>, step: bool, locale: Locale) -> String {
        match (locale, steed) {
            (Locale::En, Some(steed)) => format!(
                "{} {} on a set of sharp iron spikes!",
                capitalize_first(steed),
                if step { "steps" } else { "lands" }
            ),
            (Locale::En, None) => format!(
                "You {} on a set of sharp iron spikes!",
                if step { "step" } else { "land" }
            ),
            (Locale::Uk, Some(steed)) => format!(
                "{} {} на гострі залізні шипи!",
                capitalize_first(steed),
                if step { "ступає" } else { "падає" }
            ),
            (Locale::Uk, None) => format!(
                "Ви {} на гострі залізні шипи!",
                if step {
                    "ступаєте"
                } else {
                    "падаєте"
                }
            ),
        }
    }

    /// C `poisoned("spikes", ..)` (attrib.c:337): "The spikes were poisoned!"
    pub fn spikes_were_poisoned(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The spikes were poisoned!",
            Locale::Uk => "Шипи були отруєні!",
        }
    }

    /// C `trapeffect_pit` (trap.c:1977): `openfallingtrap`'s flyer.
    pub fn mon_doesnt_fall_into_pit(who: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(who, locale);
        match locale {
            Locale::En => format!("{who} doesn't fall into the pit."),
            Locale::Uk => format!("{who} не падає в яму."),
        }
    }

    /// C `trapeffect_pit` (trap.c:1991); `dragged` into a pit of Sokoban.
    pub fn mon_falls_into_pit(
        who: &MonsterView,
        dragged: bool,
        yours: bool,
        locale: Locale,
    ) -> String {
        let who = monnam_cap(who, locale);
        match locale {
            Locale::En => format!(
                "{who} {} into {} pit!",
                if dragged { "is dragged" } else { "falls" },
                a_your(yours)
            ),
            Locale::Uk if dragged => format!("{who}: щось затягує в {}яму!", your_uk(yours)),
            Locale::Uk => format!("{who} падає в {}яму!", your_uk(yours)),
        }
    }

    /// C `trapeffect_hole` (trap.c:2046): `openfallingtrap`'s flyer.
    pub fn mon_doesnt_fall_through(who: &MonsterView, trapdoor: bool, locale: Locale) -> String {
        match (locale, trapdoor) {
            (Locale::En, true) => format!(
                "A trap door opens, but {} doesn't fall through.",
                mon_nam(who, locale)
            ),
            (Locale::En, false) => {
                format!("{} doesn't fall through the hole.", monnam_cap(who, locale))
            }
            (Locale::Uk, true) => format!(
                "Люк відчиняється, але {} не провалюється.",
                mon_nam(who, locale)
            ),
            (Locale::Uk, false) => {
                format!("{} не провалюється в діру.", monnam_cap(who, locale))
            }
        }
    }

    /// C `trapeffect_hole` (trap.c:2060): a hole of Sokoban.
    pub fn mon_yanked_down(who: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(who, locale);
        match locale {
            Locale::En => format!("{who} seems to be yanked down!"),
            Locale::Uk => format!("{who}: здається, щось тягне вниз!"),
        }
    }
}

fn pick(locale: Locale, en: &str, uk: &str) -> String {
    match locale {
        Locale::En => en.into(),
        Locale::Uk => uk.into(),
    }
}
