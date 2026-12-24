//! The lines of the ball a punished hero drags along (C ball.c).

use nethacked_types::Locale;

use crate::Messages;

/// A line of ball.c without a changing part, but for `Tug`'s `You_feel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BallLine {
    /// `ballrelease`.
    Startled,
    /// `drag_ball`, overloaded; whether she carries anything.
    CannotDrag {
        carries: bool,
    },
    /// `drag_ball`, a chain over a pit or water.
    JerkedBack,
    /// `drop_ball`: what the ball pulls her out of.
    PulledOut(PulledOutOf),
    /// `drop_ball`, a web.
    WebDestroyed,
    /// `drag_down`.
    LoseGrip,
    DragsDownstairs,
    SmacksIntoYou,
    /// `bury_an_obj` (dig.c).
    BallBuried,
    /// `scatter` (explode.c).
    ChainShatters,
    /// `litter_scatter` (shk.c), aloud.
    JunkOut,
    /// `in_container` (pickup.c).
    MustBeKidding,
}

/// C `drop_ball`'s traps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PulledOutOf {
    Pit,
    Web,
    Lava,
    BearTrap,
}

impl BallLine {
    fn en(self) -> &'static str {
        match self {
            BallLine::Startled => "Startled, you drop the iron ball.",
            BallLine::CannotDrag { carries: true } => {
                "You cannot carry all that and also drag the heavy iron ball."
            }
            BallLine::CannotDrag { carries: false } => "You cannot drag the heavy iron ball.",
            BallLine::JerkedBack => "You are jerked back by the iron ball!",
            BallLine::PulledOut(PulledOutOf::Pit) => "The ball pulls you out of the pit!",
            BallLine::PulledOut(PulledOutOf::Web) => "The ball pulls you out of the web!",
            BallLine::PulledOut(PulledOutOf::Lava) => "The ball pulls you out of the lava!",
            BallLine::PulledOut(PulledOutOf::BearTrap) => {
                "The ball pulls you out of the bear trap!"
            }
            BallLine::WebDestroyed => "The web is destroyed!",
            BallLine::LoseGrip => "You lose your grip on the iron ball.",
            BallLine::DragsDownstairs => "The iron ball drags you downstairs!",
            BallLine::SmacksIntoYou => "The iron ball smacks into you!",
            BallLine::BallBuried => "The iron ball gets buried!",
            BallLine::ChainShatters => "The chain shatters!",
            BallLine::JunkOut => "\"Get your junk out of my wall!\"",
            BallLine::MustBeKidding => "You must be kidding.",
        }
    }

    fn uk(self) -> &'static str {
        match self {
            BallLine::Startled => "Від несподіванки ви впускаєте залізну кулю.",
            BallLine::CannotDrag { carries: true } => {
                "Ви не можете нести все це й ще тягти важку залізну кулю."
            }
            BallLine::CannotDrag { carries: false } => "Ви не можете тягти важку залізну кулю.",
            BallLine::JerkedBack => "Залізна куля смикає вас назад!",
            BallLine::PulledOut(PulledOutOf::Pit) => "Куля витягає вас із ями!",
            BallLine::PulledOut(PulledOutOf::Web) => "Куля витягає вас із павутини!",
            BallLine::PulledOut(PulledOutOf::Lava) => "Куля витягає вас із лави!",
            BallLine::PulledOut(PulledOutOf::BearTrap) => "Куля витягає вас із капкана!",
            BallLine::WebDestroyed => "Павутину знищено!",
            BallLine::LoseGrip => "Ви не втримуєте залізну кулю.",
            BallLine::DragsDownstairs => "Залізна куля тягне вас униз сходами!",
            BallLine::SmacksIntoYou => "Залізна куля врізається у вас!",
            BallLine::BallBuried => "Залізну кулю засипає!",
            BallLine::ChainShatters => "Ланцюг розлітається на друзки!",
            BallLine::JunkOut => "«Приберіть свій мотлох з моєї стіни!»",
            BallLine::MustBeKidding => "Ви, мабуть, жартуєте.",
        }
    }
}

impl Messages {
    pub fn ball_line(line: BallLine, locale: Locale) -> &'static str {
        match locale {
            Locale::En => line.en(),
            Locale::Uk => line.uk(),
        }
    }

    /// `ballfall`; `head` is C `body_part(HEAD)`.
    pub fn ball_falls_on(head: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The iron ball falls on your {head}."),
            Locale::Uk => "Залізна куля падає вам на голову.".into(),
        }
    }

    /// `drag_ball` and `hurtle`; `feel` is the opening of `You_feel`.
    pub fn ball_tug(feel: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{feel} a tug from the iron ball."),
            Locale::Uk => "Ви відчуваєте ривок залізної кулі.".into(),
        }
    }

    /// C `bhit` (zap.c), a thrown ball that meets a boulder: `ball` is
    /// `The(distant_name(obj, xname))`, `boulder` `an(xname(bobj))`.
    pub fn ball_hits_boulder(ball: &str, boulder: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{ball} hits {boulder}."),
            Locale::Uk => format!("{ball} влучає в {boulder}."),
        }
    }

    /// C `bhit` (zap.c), her own ball where she could not follow.
    pub fn ball_jerks_to_halt(ball: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{ball} jerks to an abrupt halt."),
            Locale::Uk => format!("{ball} різко зупиняється."),
        }
    }

    /// C `steal` (steal.c), who finds nothing but a chain to a buried ball.
    pub fn takes_off_unseen_chain(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} takes off your unseen chain."),
            Locale::Uk => format!("{who} знімає з вас невидимий ланцюг."),
        }
    }

    /// `litter`: `what` is `yname(otmp)`, `fall` C `otense(otmp, "fall")`.
    pub fn litter_falls(what: &str, one: bool, fall: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let it = if one { "it" } else { "they" };
                format!("You drop {what} and {it} {fall} down the stairs with you.")
            }
            Locale::Uk => {
                let falls = if one { "падає" } else { "падають" };
                format!("Ви впускаєте {what}, і це {falls} сходами разом з вами.")
            }
        }
    }

    /// `drop_ball`, out of a bear trap: `leg` is C `body_part(LEG)`.
    pub fn leg_severely_damaged(left: bool, leg: &str, locale: Locale) -> String {
        match (locale, left) {
            (Locale::En, true) => format!("Your left {leg} is severely damaged."),
            (Locale::En, false) => format!("Your right {leg} is severely damaged."),
            (Locale::Uk, true) => "Вашу ліву ногу сильно ушкоджено.".into(),
            (Locale::Uk, false) => "Вашу праву ногу сильно ушкоджено.".into(),
        }
    }
}
