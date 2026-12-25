//! The lines of a hero whom a trap or the floor holds, and the questions
//! before she walks into one.

use nethacked_types::Locale;

use crate::equipment::surface_uk;
use crate::{capitalize_first, Messages};

/// What holds the hero (hack.c `trapmove`: its predicament and culprit).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeldIn<'a> {
    BearTrap,
    Web,
    Lava,
    /// `surface()` of her square.
    Floor(&'a str),
    BuriedBall,
}

/// How the hero comes to the edge of a pit (trap.c `climb_pit`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum EdgeWay {
    Floats,
    Rides,
    Crawls,
}

/// A trap's `defsyms[]` explanation in Ukrainian.
fn trap_uk(trap: &str) -> &str {
    match trap {
        "arrow trap" => "стріла",
        "dart trap" => "дротик",
        "falling rock trap" => "каменепад",
        "squeaky board" => "скрипуча дошка",
        "bear trap" => "капкан",
        "land mine" => "міна",
        "rolling boulder trap" => "валун, що котиться",
        "sleeping gas trap" => "сонний газ",
        "rust trap" => "іржа",
        "fire trap" => "вогонь",
        "pit" => "яма",
        "spiked pit" => "яма з шипами",
        "hole" => "діра",
        "trap door" => "люк",
        "trapped door" => "двері з пасткою",
        "trapped chest" => "скриня з пасткою",
        "teleportation trap" => "телепорт",
        "level teleporter" => "телепорт між рівнями",
        "magic portal" => "магічний портал",
        "web" => "павутина",
        "statue trap" => "статуя-пастка",
        "magic trap" => "магічна пастка",
        "anti-magic field" => "антимагічне поле",
        "polymorph trap" => "перетворення",
        "vibrating square" => "вібруючий квадрат",
        other => other,
    }
}

impl Messages {
    /// C `trapmove` (hack.c:1567-1667): she, or her `steed`, is still held.
    pub fn held_in(held: HeldIn<'_>, steed: Option<&str>, locale: Locale) -> String {
        let where_ = match (locale, held) {
            (Locale::En, HeldIn::BearTrap) => "caught in a bear trap".into(),
            (Locale::En, HeldIn::Web) => "stuck to the web".into(),
            (Locale::En, HeldIn::Lava) => "stuck in the lava".into(),
            (Locale::En, HeldIn::Floor(surface)) => format!("stuck in the {surface}"),
            (Locale::En, HeldIn::BuriedBall) => "chained to the buried ball".into(),
            (Locale::Uk, HeldIn::BearTrap) => "капкан".into(),
            (Locale::Uk, HeldIn::Web) => "павутина".into(),
            (Locale::Uk, HeldIn::Lava) => "лава".into(),
            (Locale::Uk, HeldIn::Floor(surface)) => {
                return match steed {
                    None => format!("Ви застрягли в {}.", surface_uk(surface)),
                    Some(steed) => format!(
                        "{} застрягає в {}.",
                        capitalize_first(steed),
                        surface_uk(surface)
                    ),
                }
            }
            (Locale::Uk, HeldIn::BuriedBall) => "ланцюг закопаної кулі".to_string(),
        };
        match (locale, steed) {
            (Locale::En, None) => format!("You are {where_}."),
            (Locale::En, Some(steed)) if held == HeldIn::BuriedBall => {
                format!("You and {steed} are {where_}.")
            }
            (Locale::En, Some(steed)) => format!("{} is {where_}.", capitalize_first(steed)),
            (Locale::Uk, None) => format!("Вас тримає {where_}."),
            (Locale::Uk, Some(steed)) => {
                format!("Вашого скакуна ({steed}) тримає {where_}.")
            }
        }
    }

    /// C `trapmove` (hack.c:1590).
    pub fn sting_cuts_the_web(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Sting cuts through the web!",
            Locale::Uk => "Жало розтинає павутину!",
        }
    }

    /// C `trapmove` (hack.c:1602).
    pub fn out_of_the_web(steed: Option<&str>, locale: Locale) -> String {
        match (locale, steed) {
            (Locale::En, None) => "You disentangle yourself.".into(),
            (Locale::En, Some(steed)) => {
                format!("{} breaks out of the web.", capitalize_first(steed))
            }
            (Locale::Uk, None) => "Ви виплутуєтеся.".into(),
            (Locale::Uk, Some(steed)) => {
                format!("{} виривається з павутини.", capitalize_first(steed))
            }
        }
    }

    /// C `trapmove` (hack.c:1621).
    pub fn edge_of_the_lava(steed: Option<&str>, locale: Locale) -> String {
        match (locale, steed) {
            (Locale::En, None) => "You pull yourself to the edge of the lava.".into(),
            (Locale::En, Some(steed)) => format!("You lead {steed} to the edge of the lava."),
            (Locale::Uk, None) => "Ви дотягуєтеся до краю лави.".into(),
            (Locale::Uk, Some(steed)) => {
                format!("Ви з вашим скакуном ({steed}) дістаєтеся краю лави.")
            }
        }
    }

    /// C `trapmove` (hack.c:1647).
    pub fn within_the_chains_reach(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You move within the chain's reach.",
            Locale::Uk => "Ви рухаєтеся, скільки сягає ланцюг.",
        }
    }

    /// C `trapmove` (hack.c:1672): from a trap, or from the buried `ball`.
    pub fn finally_free(steed: Option<&str>, ball: bool, locale: Locale) -> String {
        match (locale, steed) {
            (Locale::En, None) => format!(
                "You finally {} free.",
                if ball { "wrench the ball" } else { "wriggle" }
            ),
            (Locale::En, Some(steed)) => format!(
                "{} finally {} free.",
                capitalize_first(steed),
                if ball { "wrenches the ball" } else { "lurches" }
            ),
            (Locale::Uk, None) if ball => "Ви нарешті вириваєте кулю.".into(),
            (Locale::Uk, None) => "Ви нарешті вивільняєтеся.".into(),
            (Locale::Uk, Some(steed)) => format!(
                "{} нарешті {}.",
                capitalize_first(steed),
                if ball {
                    "вириває кулю"
                } else {
                    "вивільняється"
                }
            ),
        }
    }

    /// C `climb_pit` (trap.c:4196): the hero passes through walls.
    pub fn ascend_from_the_pit(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You ascend from the pit.",
            Locale::Uk => "Ви підіймаєтеся з ями.",
        }
    }

    /// C `climb_pit` (trap.c:4201, 4204): a boulder is in the pit; the leg
    /// gets `stuck`, and comes free.
    pub fn leg_in_a_crevice(stuck: bool, leg: &str, locale: Locale) -> String {
        match (locale, stuck) {
            (Locale::En, true) => format!("Your {leg} gets stuck in a crevice."),
            (Locale::En, false) => format!("You free your {leg}."),
            (Locale::Uk, true) => "Ваша нога застрягає в розколині.".into(),
            (Locale::Uk, false) => "Ви вивільняєте ногу.".into(),
        }
    }

    /// C `climb_pit` (trap.c:4208): `verb` is C's `u_locomotion("climb")`.
    pub fn climb_from_the_pit(verb: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You {verb} from the pit."),
            Locale::Uk => "Ви вибираєтеся з ями.".into(),
        }
    }

    /// C `climb_pit` (trap.c:4214).
    pub fn to_the_edge_of_the_pit(how: EdgeWay, locale: Locale) -> &'static str {
        match (locale, how) {
            (Locale::En, EdgeWay::Floats) => {
                "You struggle against the air currents and float to the edge of the pit."
            }
            (Locale::En, EdgeWay::Rides) => "You ride to the edge of the pit.",
            (Locale::En, EdgeWay::Crawls) => "You crawl to the edge of the pit.",
            (Locale::Uk, EdgeWay::Floats) => {
                "Ви боретеся з потоками повітря й допливаєте до краю ями."
            }
            (Locale::Uk, EdgeWay::Rides) => "Ви виїжджаєте на край ями.",
            (Locale::Uk, EdgeWay::Crawls) => "Ви виповзаєте на край ями.",
        }
    }

    /// C `climb_pit` (trap.c:4227): `steed` is C's `YMonnam`.
    pub fn still_in_a_pit(steed: Option<&str>, locale: Locale) -> String {
        match (locale, steed) {
            (Locale::En, None) => "You are still in a pit.".into(),
            (Locale::En, Some(steed)) => format!("{steed} is still in a pit."),
            (Locale::Uk, None) => "Ви все ще в ямі.".into(),
            (Locale::Uk, Some(steed)) => format!("{steed} все ще в ямі."),
        }
    }

    /// C `climb_pit` (trap.c:4230), to a hallucinating hero.
    pub fn you_cant_get_up(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You've fallen, and you can't get up.",
            Locale::Uk => "Ви впали й не можете підвестися.",
        }
    }

    /// C `avoid_trap_andor_region` (hack.c:2546): `verb` is C's
    /// `u_locomotion("step")`.
    pub fn step_into_that_cloud(verb: &str, poison: bool, locale: Locale) -> String {
        match (locale, poison) {
            (Locale::En, true) => format!("{} into that poison gas cloud?", capitalize_first(verb)),
            (Locale::En, false) => format!("{} into that vapor cloud?", capitalize_first(verb)),
            (Locale::Uk, true) => "Увійти в цю хмару отруйного газу?".into(),
            (Locale::Uk, false) => "Увійти в цю хмару пари?".into(),
        }
    }

    /// C `avoid_trap_andor_region` (hack.c:2574): `trap` is the trap's
    /// `defsyms[]` explanation.
    pub fn really_step(verb: &str, into: bool, trap: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "Really {verb} {} that {trap}?",
                if into { "into" } else { "onto" }
            ),
            Locale::Uk => format!("Справді ступити туди? Там пастка: {}.", trap_uk(trap)),
        }
    }

    /// C `float_up` (trap.c:3949): lava holds her legs.
    pub fn body_pulls_upward(legs: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your body pulls upward, but your {legs} are still stuck."),
            Locale::Uk => "Ваше тіло тягне вгору, але ноги все ще застрягли.".into(),
        }
    }

    /// C `float_up` (trap.c:3963): the buried ball holds her, under a `floor`
    /// or the ground.
    pub fn lighter_but_chained(floor: bool, leg: &str, locale: Locale) -> String {
        let line = match (locale, floor) {
            (Locale::En, _) => {
                let floor = if floor { "floor" } else { "ground" };
                return format!(
                    "You feel lighter, but your {leg} is still chained to the {floor}."
                );
            }
            (Locale::Uk, true) => "Ви почуваєтеся легше, але нога все ще прикута до підлоги.",
            (Locale::Uk, false) => "Ви почуваєтеся легше, але нога все ще прикута до землі.",
        };
        line.into()
    }

    /// C `float_up` (trap.c:3970).
    pub fn float_up_slightly(leg: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You float up slightly, but your {leg} is still stuck."),
            Locale::Uk => "Ви трохи злітаєте, але нога все ще застрягла.".into(),
        }
    }
}
