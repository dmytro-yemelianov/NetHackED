//! The lines of digging (dig.c; M6a D1). A line that names an object takes
//! the name `objnam` built, in the hero's language.

use nethacked_types::Locale;

use crate::monnam::{monnam_cap, MonsterView};
use crate::{t_explain, Messages};

mod beam;
mod chew;
mod fall;
mod hole;
mod pick;
mod push;

pub use chew::{ChewDone, ChewTarget};
pub use fall::{BarSound, GateStr, Muffled};
pub use hole::{AdjPit, DigFail, GraveFind};
pub(crate) use pick::dig_killer_uk;
pub use pick::{DigDone, DigTarget, Fumble, Swing};
pub use push::{next_boulder, BoulderPlug, PastBoulder};

/// The nominative of a name of C's `surface()`.
pub(super) fn surface_nom_uk(surface: &str) -> &'static str {
    match surface {
        "water" => "вода",
        "ice" => "лід",
        "lava" => "лава",
        "bridge" => "міст",
        "altar" => "вівтар",
        "headstone" => "надгробок",
        "fountain" => "фонтан",
        "sink" => "раковина",
        "stairs" => "сходи",
        "wall" => "стіна",
        "doorway" => "поріг",
        "floor" => "підлога",
        "maw" => "паща",
        "husk" => "оболонка",
        _ => "земля",
    }
}

/// The genitive ("дістатися до") of what C's `cant_reach_floor` and
/// `ceiling()` name.
pub(crate) fn reach_uk(what: &str) -> &'static str {
    match what {
        "boulder" => "валуна",
        "statue" => "статуї",
        "bottom of the pit" => "дна ями",
        "vault's ceiling" => "стелі сховища",
        "temple's ceiling" => "стелі храму",
        "shop's ceiling" => "стелі крамниці",
        "ceiling" => "стелі",
        "water above" => "води над вами",
        "flames above" => "полум'я над вами",
        "expanse above" => "простору над вами",
        "water's surface" => "поверхні води",
        "sky" => "неба",
        "rock cavern" | "rock above" => "скелі над вами",
        "floor" => "підлоги",
        "water" => "води",
        "ice" => "льоду",
        "lava" => "лави",
        "stairs" => "сходів",
        "altar" => "вівтаря",
        _ => "землі",
    }
}

/// "water" or "lava" (C `hliquid`), as the subject of a line.
// not modelled: hliquid's liquids of a hallucinating hero (M8)
fn liquid(lava: bool, locale: Locale) -> &'static str {
    match (locale, lava) {
        (Locale::En, true) => "lava",
        (Locale::En, false) => "water",
        (Locale::Uk, true) => "лава",
        (Locale::Uk, false) => "вода",
    }
}

impl Messages {
    /// C `stop_occupation` of a dig: "You stop digging." or "chopping".
    pub fn stop_digging(chopping: bool, locale: Locale) -> &'static str {
        match (locale, chopping) {
            (Locale::En, false) => "You stop digging.",
            (Locale::En, true) => "You stop chopping.",
            (Locale::Uk, false) => "Ви перестаєте копати.",
            (Locale::Uk, true) => "Ви перестаєте рубати.",
        }
    }

    /// C `use_pick_axe2`'s `gn.nomovemsg` of a pick caught in a web.
    pub fn pull_free(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You pull free.",
            Locale::Uk => "Ви вивільняєтеся.",
        }
    }

    /// C `getdir` of a hero who has no diagonal way.
    pub fn cant_orient_yourself(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You can't orient yourself that direction.",
            Locale::Uk => "Ви не можете повернутися в той бік.",
        }
    }

    /// C `cant_reach_floor` (engrave.c) and `You_cant("reach the %s.")`.
    pub fn cant_reach(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You can't reach the {what}."),
            Locale::Uk => format!("Ви не дістаєте до {}.", reach_uk(what)),
        }
    }

    /// C `mkcavearea` (Plane of Earth): the ceiling falls (`rockit`), or a
    /// cave opens where the hero stood in a corridor (`new_cave`) or grows.
    pub fn cave_area(rockit: bool, new_cave: bool, locale: Locale) -> &'static str {
        match (locale, rockit, new_cave) {
            (Locale::En, true, _) => "Crash!  The ceiling collapses around you!",
            (Locale::En, false, true) => "A mysterious force creates a cave around you!",
            (Locale::En, false, false) => "A mysterious force extends the cave around you!",
            (Locale::Uk, true, _) => "Гуркіт!  Стеля навколо вас обвалюється!",
            (Locale::Uk, false, true) => "Таємнича сила створює навколо вас печеру!",
            (Locale::Uk, false, false) => "Таємнича сила розширює печеру навколо вас!",
        }
    }

    /// C `watch_dig` to a hero who damages a tree or a fountain of the town.
    pub fn watch_stop_damaging_feature(tree: bool, locale: Locale) -> &'static str {
        match (locale, tree) {
            (Locale::En, true) => "\"Hey, stop damaging that tree!\"",
            (Locale::En, false) => "\"Hey, stop damaging that fountain!\"",
            (Locale::Uk, true) => "«Гей, не псуй це дерево!»",
            (Locale::Uk, false) => "«Гей, не псуй цей фонтан!»",
        }
    }

    /// C `digactualhole`: a flyer or a floater over a new pit.
    pub fn mon_over_the_pit(mon: &MonsterView, flies: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match (locale, flies) {
            (Locale::En, true) => format!("{who} flies over the pit."),
            (Locale::En, false) => format!("{who} floats over the pit."),
            (Locale::Uk, true) => format!("{who} літає над ямою."),
            (Locale::Uk, false) => format!("{who} ширяє над ямою."),
        }
    }

    /// C `digactualhole` on a dungeon's last level.
    pub fn mon_avoids_the_trap(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} avoids the trap."),
            Locale::Uk => format!("{who} уникає пастки."),
        }
    }

    /// C `dig`: `You("destroy %s with %s.")`, the trap by its name, known
    /// or not.
    pub fn destroy_the_trap(trap: &str, seen: bool, pick: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let trap = match seen {
                    true => crate::grammar::the(trap),
                    false => crate::grammar::an(trap),
                };
                format!("You destroy {trap} with {pick}.")
            }
            Locale::Uk => format!("Ви знищуєте пастку ({}): {pick}.", t_explain(trap, locale)),
        }
    }
}
