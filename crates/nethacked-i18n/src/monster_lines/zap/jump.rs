//! The lines of a jump (C apply.c `jump`, `is_valid_jump_pos`), of hurt legs
//! (do.c `legs_in_no_shape`) and of a steed that stays (steed.c `stucksteed`).

use nethacked_types::Locale;

use super::pick;
use crate::equipment::WoundedLeg;
use crate::{makeplural, Messages};

/// What a hero who jumps, or would, is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpLine {
    NoLegs,
    NotFar,
    Bounce,
    Kidding,
    Swish,
    Swimming,
    Flail,
    NoTraction,
    Loaded,
    NoStrength,
    IllegalMove,
    TooFar,
    NotThere,
    LandUnseen,
    OutOfDoorway,
    Obstacle,
    BearTrap,
    LeapFromPit,
    TearWeb,
    DownAgain { flies: bool },
    InPlace { hops: bool },
}

/// What hurt legs are in no shape for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegWork {
    Jumping,
    Kicking,
    Riding,
}

impl LegWork {
    fn en(self) -> &'static str {
        match self {
            LegWork::Jumping => "jumping",
            LegWork::Kicking => "kicking",
            LegWork::Riding => "riding",
        }
    }

    fn uk(self) -> &'static str {
        match self {
            LegWork::Jumping => "стрибати",
            LegWork::Kicking => "копати",
            LegWork::Riding => "їхати верхи",
        }
    }
}

impl JumpLine {
    /// The refusals before the question, and the magic that goes nowhere.
    fn before(self) -> Option<(&'static str, &'static str)> {
        use JumpLine as J;
        Some(match self {
            J::NoLegs => (
                "You can't jump; you have no legs!",
                "Ви не можете стрибати: у вас нема ніг!",
            ),
            J::NotFar => ("You can't jump very far.", "Ви не вмієте далеко стрибати."),
            J::Bounce => ("You bounce around a little.", "Ви трохи підстрибуєте."),
            J::Kidding => ("You've got to be kidding!", "Ви, мабуть, жартуєте!"),
            J::Swish => ("You swish around a little.", "Ви трохи хлюпаєтеся."),
            J::Swimming => (
                "This calls for swimming, not jumping!",
                "Тут треба плавати, а не стрибати!",
            ),
            J::Flail => ("You flail around a little.", "Ви трохи борсаєтеся."),
            J::NoTraction => (
                "You don't have enough traction to jump.",
                "Вам нема від чого відштовхнутися для стрибка.",
            ),
            J::Loaded => (
                "You are carrying too much to jump!",
                "Ви несете забагато, щоб стрибати!",
            ),
            J::NoStrength => (
                "You lack the strength to jump!",
                "Вам бракує сили, щоб стрибнути!",
            ),
            _ => return None,
        })
    }

    fn after(self) -> (&'static str, &'static str) {
        use JumpLine as J;
        match self {
            J::IllegalMove => ("Illegal move!", "Неправильний хід!"),
            J::TooFar => ("Too far!", "Задалеко!"),
            J::NotThere => ("You cannot jump there!", "Туди стрибнути не можна!"),
            J::LandUnseen => (
                "You cannot see where to land!",
                "Вам не видно, куди приземлитися!",
            ),
            J::OutOfDoorway => (
                "You can't jump diagonally out of a doorway.",
                "З дверного отвору навскіс не стрибнути.",
            ),
            J::Obstacle => (
                "There is an obstacle preventing that jump.",
                "Такому стрибку щось заважає.",
            ),
            J::BearTrap => (
                "You rip yourself free of the bear trap!  Ouch!",
                "Ви вириваєтеся з капкана! Ой!",
            ),
            J::LeapFromPit => ("You leap from the pit!", "Ви вистрибуєте з ями!"),
            J::TearWeb => (
                "You tear the web apart as you pull yourself free!",
                "Вириваючись, ви розриваєте павутину!",
            ),
            J::DownAgain { flies: false } => (
                "You jump up and come back down.",
                "Ви підстрибуєте й опускаєтеся назад.",
            ),
            J::DownAgain { flies: true } => (
                "You jump up and fly back down.",
                "Ви підстрибуєте й злітаєте назад униз.",
            ),
            J::InPlace { hops: true } => (
                "You hop up and down a bit.",
                "Ви трохи стрибаєте вгору-вниз.",
            ),
            _ => (
                "You decide not to jump after all.",
                "Ви вирішуєте все ж не стрибати.",
            ),
        }
    }
}

impl Messages {
    /// C `jump` and `is_valid_jump_pos`.
    pub fn jump_line(what: JumpLine, locale: Locale) -> &'static str {
        let (en, uk) = what.before().unwrap_or_else(|| what.after());
        pick(locale, en, uk)
    }

    /// C `jump`: the magic of a held hero; `who` is `mon_nam`.
    pub fn writhe_in_grasp(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You writhe a little in the grasp of {who}!"),
            Locale::Uk => format!("Ви трохи звиваєтеся в лещатах: {who}!"),
        }
    }

    /// C `jump`: out of the lava; `lava` is `hliquid("lava")`.
    pub fn pull_above_lava(lava: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You pull yourself above the {lava}!"),
            Locale::Uk => "Ви витягаєте себе над лавою!".into(),
        }
    }

    /// C `jump`: she stays in the floor, or on the buried ball.
    pub fn strain_legs(leg: &str, ball: bool, locale: Locale) -> String {
        match (locale, ball) {
            (Locale::En, _) => {
                let held = match ball {
                    true => "attached to the buried ball",
                    false => "stuck in the floor",
                };
                format!(
                    "You strain your {}, but you're still {held}.",
                    makeplural(leg)
                )
            }
            (Locale::Uk, true) => "Ви напружуєте ноги, та закопане ядро не пускає.".into(),
            (Locale::Uk, false) => "Ви напружуєте ноги, та підлога не пускає.".into(),
        }
    }

    /// C `jump`: a steed's trap, and its jump in place; `steed` is `Monnam`,
    /// then `YMonnam`.
    pub fn steed_cannot_jump(steed: &str, trapped: bool, locale: Locale) -> String {
        match (locale, trapped) {
            (Locale::En, true) => format!("{steed} is stuck in a trap."),
            (Locale::En, false) => format!("{steed} isn't capable of jumping in place."),
            (Locale::Uk, true) => format!("{steed} не може вибратися з пастки."),
            (Locale::Uk, false) => format!("{steed} не вміє стрибати на місці."),
        }
    }

    /// C `legs_in_no_shape`; `leg` is her `body_part(LEG)`.
    pub fn legs_in_no_shape(which: WoundedLeg, leg: &str, what: LegWork, locale: Locale) -> String {
        if locale == Locale::Uk {
            let legs = match which {
                WoundedLeg::Left => "Ваша ліва нога поранена",
                WoundedLeg::Right => "Ваша права нога поранена",
                WoundedLeg::Both => "Ваші ноги поранені",
                WoundedLeg::Unsided => "Ваша нога поранена",
            };
            return format!("{legs}, {} не вийде.", what.uk());
        }
        let (side, leg, are) = match which {
            WoundedLeg::Left => ("left ", leg.to_string(), "is"),
            WoundedLeg::Right => ("right ", leg.to_string(), "is"),
            WoundedLeg::Both => ("", makeplural(leg), "are"),
            WoundedLeg::Unsided => ("", leg.to_string(), "is"),
        };
        format!("Your {side}{leg} {are} in no shape for {}.", what.en())
    }

    /// C `legs_in_no_shape` of the steed; `steed` is `Monnam`.
    pub fn steed_in_no_shape(steed: &str, what: LegWork, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{steed} is in no shape for {}.", what.en()),
            Locale::Uk => format!("{steed} не в змозі {}.", what.uk()),
        }
    }

    /// C `stucksteed`; `steed` is `YMonnam`.
    pub fn steed_stays(steed: &str, eats: bool, locale: Locale) -> String {
        match (locale, eats) {
            (Locale::En, false) => format!("{steed} won't move!"),
            (Locale::En, true) => format!("{steed} is still eating."),
            (Locale::Uk, false) => format!("{steed} не рухається!"),
            (Locale::Uk, true) => format!("{steed} ще їсть."),
        }
    }
}
