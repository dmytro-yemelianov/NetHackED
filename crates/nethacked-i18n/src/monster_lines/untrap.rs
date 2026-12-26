//! The lines of `#untrap` at a trap of the floor (trap.c; M6a T4).

use nethacked_types::Locale;

use crate::grammar::{an, the};
use crate::{capitalize_first, t_explain, Messages};

/// Why C `could_untrap` refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CantUntrap<'a> {
    /// Loaded too much.
    Strained,
    /// A form without hands, or one that never moves.
    NoHands,
    /// The monster she sticks to, by name.
    LetGo(&'a str),
    /// Her hands, as her form has them.
    Busy(&'a str),
    /// The surface out of her reach.
    Floor(&'a str),
}

/// What the hero took apart: C's object of `You("disarm %s %s.")`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Disarmed {
    BearTrap,
    LandMine,
    /// A trap that shoots.
    Trap,
}

/// How a web goes (C `disarm_holdingtrap`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebCut<'a> {
    /// The artifact by name; Sting cuts, Fire Brand burns.
    Artifact(&'a str, bool),
    /// A blade.
    Blade,
    /// By hand.
    Hands,
}

/// The lines of `#untrap` without a name in them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum UntrapLine {
    BoulderInYourWay,
    Whoops,
    WebSticksToYou,
    DidTheRightThing,
    RepairTheBoard,
    PerilsBeyondGrasp,
    AlreadyOnTheEdge,
    TryFilling,
    NoOtherBoxes,
    NoTrapsThere,
    DoorSafelyOpen,
    TrapOnTheDoor,
    DoorNotTrapped,
    NoTrapsOnTheDoor,
    SetItOff,
    DisarmIt,
}

/// C `the_your[madeby_u]`.
fn the_your(yours: bool) -> &'static str {
    match yours {
        true => "your",
        false => "the",
    }
}

/// The parts of a body that `#untrap` speaks of, many, in the accusative.
pub(crate) fn parts_uk(parts: &str) -> &str {
    match parts {
        "arms" => "руки",
        "hands" => "руки",
        "claws" | "paws" => "лапи",
        "forelimbs" | "forelegs" => "передні лапи",
        "tentacles" => "щупальця",
        "wings" => "крила",
        "rays" => "промені",
        _ => "кінцівки",
    }
}

impl Messages {
    /// C `could_untrap`.
    pub fn cant_untrap(why: CantUntrap<'_>, locale: Locale) -> String {
        match (locale, why) {
            (Locale::En, CantUntrap::Strained) => "You're too strained to do that.".into(),
            (Locale::En, CantUntrap::NoHands) => "And just how do you expect to do that?".into(),
            (Locale::En, CantUntrap::LetGo(who)) => {
                format!("You'll have to let go of {who} first.")
            }
            (Locale::En, CantUntrap::Busy(hands)) => {
                format!("Your {hands} seem to be too busy for that.")
            }
            (Locale::En, CantUntrap::Floor(surface)) => format!("You can't reach the {surface}."),
            (Locale::Uk, CantUntrap::Strained) => "Ви надто навантажені для цього.".into(),
            (Locale::Uk, CantUntrap::NoHands) => "І як саме ви збираєтеся це зробити?".into(),
            (Locale::Uk, CantUntrap::LetGo(who)) => {
                format!("Спершу доведеться відпустити: {who}.")
            }
            (Locale::Uk, CantUntrap::Busy(hands)) => {
                format!("Ваші {}, здається, зайняті.", parts_uk(hands))
            }
            (Locale::Uk, CantUntrap::Floor(_)) => "Ви не дотягуєтеся донизу.".into(),
        }
    }

    /// The lines of [`UntrapLine`].
    pub fn untrap_line(line: UntrapLine, locale: Locale) -> &'static str {
        use UntrapLine as U;
        let (en, uk) = match line {
            U::BoulderInYourWay => ("There is a boulder in your way.", "Вам заважає валун."),
            U::Whoops => ("Whoops...", "Ой..."),
            U::WebSticksToYou => (
                "The web sticks to you.  You're caught too!",
                "Павутина липне до вас.  Ви теж застрягли!",
            ),
            U::DidTheRightThing => (
                "You feel that you did the right thing.",
                "Ви відчуваєте, що вчинили правильно.",
            ),
            U::RepairTheBoard => (
                "You repair the squeaky board.",
                "Ви лагодите скрипучу дошку.",
            ),
            U::PerilsBeyondGrasp => (
                "The perils lurking there are beyond your grasp.",
                "Небезпеки, що там чигають, вам недосяжні.",
            ),
            U::AlreadyOnTheEdge => (
                "You are already on the edge of the pit.",
                "Ви вже на краю ями.",
            ),
            U::TryFilling => (
                "Try filling the pit instead.",
                "Краще спробуйте засипати яму.",
            ),
            U::NoOtherBoxes => (
                "There are no other chests or boxes here.",
                "Інших скринь чи ящиків тут немає.",
            ),
            U::NoTrapsThere => (
                "You know of no traps there.",
                "Ви не знаєте там жодної пастки.",
            ),
            U::DoorSafelyOpen => ("This door is safely open.", "Ці двері безпечно відчинені."),
            U::TrapOnTheDoor => (
                "You find a trap on the door!",
                "Ви знаходите пастку на дверях!",
            ),
            U::DoorNotTrapped => (
                "This door was not trapped.",
                "На цих дверях не було пастки.",
            ),
            U::NoTrapsOnTheDoor => (
                "You find no traps on the door.",
                "Ви не знаходите пасток на дверях.",
            ),
            U::SetItOff => ("You set it off!", "Вона спрацьовує!"),
            U::DisarmIt => ("You disarm it!", "Ви знешкоджуєте її!"),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// C `try_disarm`: `pline("%s is in the way.", Monnam(mtmp))`.
    pub fn is_in_the_way(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} is in the way."),
            Locale::Uk => format!("{who} заважає."),
        }
    }

    /// C `try_disarm`: the trap is out of her reach.
    pub fn unable_to_reach_trap(trap: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You are unable to reach the {trap}!"),
            Locale::Uk => format!("Ви не можете дістатися: {}!", t_explain(trap, locale)),
        }
    }

    /// C `try_disarm`: the monster stays in the web.
    pub fn remains_entangled(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} remains entangled."),
            Locale::Uk => format!("{who} далі в павутині."),
        }
    }

    /// C `try_disarm`: a try that did no harm.
    pub fn trap_is_difficult(
        (yours, here): (bool, bool),
        trap: &str,
        web: bool,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let which = match (yours, here) {
                    (true, _) => "Your",
                    (false, true) => "This",
                    (false, false) => "That",
                };
                let verb = if web { "remove" } else { "disarm" };
                format!("{which} {trap} is difficult to {verb}.")
            }
            Locale::Uk => {
                let trap = capitalize_first(&t_explain(trap, locale));
                match web {
                    true => format!("{trap}: важко прибрати."),
                    false => format!("{trap}: важко знешкодити."),
                }
            }
        }
    }

    /// C `move_into_trap`: she could not move after "Whoops...".
    pub fn fortunately_you_dont_move(into: bool, locale: Locale) -> &'static str {
        match (locale, into) {
            (Locale::En, true) => "Fortunately, you don't move into it.",
            (Locale::En, false) => "Fortunately, you don't move onto it.",
            (Locale::Uk, true) => "На щастя, ви не потрапляєте в неї.",
            (Locale::Uk, false) => "На щастя, ви не стаєте на неї.",
        }
    }

    /// C `reward_untrap`: `pline("%s is grateful.", Monnam(mtmp))`.
    pub fn is_grateful(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} is grateful."),
            Locale::Uk => format!("{who} відчуває вдячність."),
        }
    }

    /// C `disarm_holdingtrap`: a monster out of a bear trap or a `web`.
    pub fn extract_from_trap(who: &str, yours: bool, web: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let trap = if web { "web" } else { "bear trap" };
                format!("You extract {who} from {} {trap}.", the_your(yours))
            }
            Locale::Uk => {
                let trap = if web {
                    "з павутини"
                } else {
                    "з капкана"
                };
                format!("Ви визволяєте {trap}: {who}.")
            }
        }
    }

    /// C `disarm_holdingtrap`, `disarm_landmine`, `disarm_shooting_trap`.
    pub fn you_disarm(what: Disarmed, yours: bool, locale: Locale) -> String {
        let (en, uk) = match what {
            Disarmed::BearTrap => ("bear trap", "капкан"),
            Disarmed::LandMine => ("land mine", "міну"),
            Disarmed::Trap => ("trap", "пастку"),
        };
        match locale {
            Locale::En => format!("You disarm {} {en}.", the_your(yours)),
            Locale::Uk => format!("Ви знешкоджуєте {uk}."),
        }
    }

    /// C `disarm_holdingtrap`: the web is gone.
    pub fn web_removed(how: WebCut<'_>, yours: bool, locale: Locale) -> String {
        let which = the_your(yours);
        match (locale, how) {
            (Locale::En, WebCut::Artifact(name, cuts)) => {
                let verb = if cuts { "cuts" } else { "burns" };
                format!("{name} {verb} through {which} web!")
            }
            (Locale::En, WebCut::Blade) => format!("You cut through {which} web."),
            (Locale::En, WebCut::Hands) => format!("You succeed in removing {which} web."),
            (Locale::Uk, WebCut::Artifact(name, true)) => format!("{name} розтинає павутину!"),
            (Locale::Uk, WebCut::Artifact(name, false)) => format!("{name} пропалює павутину!"),
            (Locale::Uk, WebCut::Blade) => "Ви прорізаєте павутину.".into(),
            (Locale::Uk, WebCut::Hands) => "Вам вдається прибрати павутину.".into(),
        }
    }

    /// C `untrap`: what lies out of her reach, a trap and `boxes` of
    /// containers (2 is any more).
    pub fn there_but_out_of_reach(
        trap: Option<&str>,
        boxes: usize,
        (here, mounted): (bool, bool),
        locale: Locale,
    ) -> String {
        let many = boxes > 1 || (trap.is_some() && boxes > 0);
        match locale {
            Locale::En => {
                let boxed = match boxes {
                    0 => None,
                    1 => Some("a container".to_string()),
                    _ => Some("containers".into()),
                };
                let names: Vec<String> = trap.map(an).into_iter().chain(boxed).collect();
                let (are, them) = if many { ("are", "them") } else { ("is", "it") };
                let place = if here { "here" } else { "there" };
                let riding = if mounted { " while mounted" } else { "" };
                format!(
                    "There {are} {} {place} but you can't reach {them}{riding}.",
                    names.join(" and ")
                )
            }
            Locale::Uk => {
                let boxed = match boxes {
                    0 => None,
                    1 => Some("скриня чи ящик".to_string()),
                    _ => Some("скрині чи ящики".into()),
                };
                let trap = trap.map(|t| t_explain(t, locale));
                let names: Vec<String> = trap.into_iter().chain(boxed).collect();
                let place = if here { "Тут" } else { "Там" };
                let riding = if mounted { " верхи" } else { "" };
                format!(
                    "{place}: {}, але{riding} вам не дотягнутися.",
                    names.join(", ")
                )
            }
        }
    }

    /// C `untrap`: a pit with containers in it.
    pub fn cant_do_much_about(trap: &str, stuck: bool, locale: Locale) -> String {
        match (locale, stuck) {
            (Locale::En, true) => format!(
                "You can't do much about {} that you're stuck in.",
                the(trap)
            ),
            (Locale::En, false) => format!(
                "You can't do much about {} while standing on the edge of it.",
                the(trap)
            ),
            (Locale::Uk, true) => "Ви нічого не вдієте з ямою, у якій застрягли.".into(),
            (Locale::Uk, false) => "Ви нічого не вдієте з ямою, стоячи на її краю.".into(),
        }
    }

    /// C `untrap`: the question of the trap where containers lie too.
    pub fn trap_and_boxes_question(many: bool, trap: &str, web: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let boxes = if many {
                    "are containers"
                } else {
                    "is a container"
                };
                let verb = if web { "Remove" } else { "Disarm" };
                format!(
                    "There {boxes} and {} here.  {verb} {}?",
                    an(trap),
                    the(trap)
                )
            }
            Locale::Uk => {
                let boxes = if many {
                    "скрині чи ящики"
                } else {
                    "скриня чи ящик"
                };
                let trap = t_explain(trap, locale);
                let verb = if web {
                    "Прибрати"
                } else {
                    "Знешкодити"
                };
                format!("Тут {boxes} і пастка: {trap}.  {verb} пастку?")
            }
        }
    }

    /// C `untrap`: a trapped hero.
    pub fn cannot_deal_while_trapped(trap: &str, here: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let in_it = if here { " in it" } else { "" };
                format!("You cannot deal with {} while trapped{in_it}!", the(trap))
            }
            Locale::Uk => format!(
                "Ви не впораєтеся з пасткою ({}), поки застрягли!",
                t_explain(trap, locale)
            ),
        }
    }

    /// C `untrap`: `You("cannot disable %s trap.")`.
    pub fn cannot_disable_trap(here: bool, locale: Locale) -> &'static str {
        match (locale, here) {
            (Locale::En, true) => "You cannot disable this trap.",
            (Locale::En, false) => "You cannot disable that trap.",
            (Locale::Uk, true) => "Ви не можете знешкодити цю пастку.",
            (Locale::Uk, false) => "Ви не можете знешкодити ту пастку.",
        }
    }
}
