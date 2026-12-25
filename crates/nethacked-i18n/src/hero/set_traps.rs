//! The lines of the figurine and of a trap that is set: C apply.c
//! `use_figurine`, `fig_transform`, `use_trap`, `set_trap`; dog.c
//! `make_familiar`.

use nethacked_types::Locale;

use crate::monnam::{mon_nam, MonsterView};
use crate::Messages;

fn tr(locale: Locale, (en, uk): (&'static str, &'static str)) -> &'static str {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

/// The lines of the figurine that name nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum FigurineLine {
    NoRoomInHere,
    CannotPut,
    InTree,
    InRock,
    OnBoulder,
    PileOfDust,
    Shatters,
    BadFeeling,
}

impl FigurineLine {
    /// The line in the player's language.
    pub fn text(self, locale: Locale) -> &'static str {
        let both = match self {
            Self::NoRoomInHere => (
                "You don't have enough room in here.",
                "Тут усередині замало місця.",
            ),
            Self::CannotPut => (
                "You cannot put the figurine there.",
                "Туди статуетку не поставити.",
            ),
            Self::InTree => (
                "You cannot place a figurine in a tree!",
                "Статуетку не поставити в дерево!",
            ),
            Self::InRock => (
                "You cannot place a figurine in solid rock!",
                "Статуетку не поставити в суцільну скелю!",
            ),
            Self::OnBoulder => (
                "You cannot fit the figurine on the boulder.",
                "Статуетка не вміститься на валуні.",
            ),
            Self::PileOfDust => ("... into a pile of dust.", "... на купку пилу."),
            Self::Shatters => (
                "The figurine writhes and then shatters into pieces!",
                "Статуетка звивається, а тоді розлітається на друзки!",
            ),
            Self::BadFeeling => (
                "You get a bad feeling about this.",
                "У вас погане передчуття щодо цього.",
            ),
        };
        tr(locale, both)
    }
}

/// Where the hero lets a figurine come to life.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum FigurineSet {
    Beside,
    Released,
    Tossed,
    OnGround,
}

/// The pack a monster carried a figurine in.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub enum DropsFrom<'a> {
    YourPack,
    /// `s_suffix(a_monnam)`, or the name alone in Ukrainian.
    MonsterPack(&'a str),
    EmptyWater,
    ThinAir,
}

/// How a monster out of a figurine is gone at once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hides<'a> {
    /// It stays in sight.
    No,
    /// `locomotion` and the object.
    Under(&'a str, &'a str),
    /// "and vanish".
    Vanishes,
}

impl Hides<'_> {
    fn text(self, locale: Locale) -> String {
        match (locale, self) {
            (_, Self::No) => String::new(),
            (Locale::En, Self::Under(verb, what)) => format!(" and {verb} under {what}"),
            (Locale::En, Self::Vanishes) => " and vanish".into(),
            (Locale::Uk, Self::Under(verb, what)) => format!(" і {verb} під: {what}"),
            (Locale::Uk, Self::Vanishes) => " і зникає".into(),
        }
    }
}

/// Why no trap can be set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum CantSetTrap {
    WithoutHands,
    Stunned,
    Swallowed,
    Engulfed,
    Underwater,
    Levitating,
    InWater,
    InLava,
    OnLadder,
    OnStairs,
    Here,
    Midair,
    InCloud,
    InThisPlace,
}

/// What she says of the trap in her hands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum TrapWork {
    Resume,
    Begin,
}

/// `trapname` of what can be set, as an object of the verb.
fn trap_uk(trap: &str) -> &'static str {
    match trap {
        "land mine" => "міну",
        _ => "капкан",
    }
}

impl Messages {
    /// C `use_figurine`: how it is let go, and that it transforms.
    pub fn figurine_transforms(how: FigurineSet, blind: bool, locale: Locale) -> String {
        let (en, uk) = match how {
            FigurineSet::Beside => ("set the figurine beside you", "ставите статуетку поруч"),
            FigurineSet::Released => ("release the figurine", "відпускаєте статуетку"),
            FigurineSet::Tossed => (
                "toss the figurine into the air",
                "підкидаєте статуетку в повітря",
            ),
            FigurineSet::OnGround => (
                "set the figurine on the ground",
                "ставите статуетку на землю",
            ),
        };
        match (locale, blind) {
            (Locale::En, false) => format!("You {en} and it transforms."),
            (Locale::En, true) => format!("You {en} and it supposedly transforms."),
            (Locale::Uk, false) => format!("Ви {uk}, і вона перетворюється."),
            (Locale::Uk, true) => format!("Ви {uk}, і вона, мабуть, перетворюється."),
        }
    }

    /// C `fig_transform`: `verb` is `locomotion(ptr, "drop")`.
    pub fn something_drops_from_pack(verb: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You feel something {verb} from your pack!"),
            Locale::Uk => format!("Ви відчуваєте, як щось {verb} з вашої торби!"),
        }
    }

    /// C `fig_transform`: `mon` is `an(m_monnam)`.
    pub fn drops_out_of(
        mon: &str,
        verb: &str,
        from: DropsFrom,
        then: Hides,
        locale: Locale,
    ) -> String {
        let then = then.text(locale);
        match locale {
            Locale::En => {
                let from = match from {
                    DropsFrom::YourPack => "your pack".to_string(),
                    DropsFrom::MonsterPack(whose) => format!("{whose} pack"),
                    DropsFrom::EmptyWater => "empty water".into(),
                    DropsFrom::ThinAir => "thin air".into(),
                };
                format!("You see {mon} {verb} out of {from}{then}!")
            }
            Locale::Uk => {
                let from = match from {
                    DropsFrom::YourPack => "вашої торби".to_string(),
                    DropsFrom::MonsterPack(who) => format!("чужої торби ({who})"),
                    DropsFrom::EmptyWater => "порожньої води".into(),
                    DropsFrom::ThinAir => "порожнього повітря".into(),
                };
                format!("Ви бачите: {mon} {verb} з {from}{then}!")
            }
        }
    }

    /// C `fig_transform`: `figurine` is `an(xname)`.
    pub fn suddenly_vanishes(figurine: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{figurine} suddenly vanishes!"),
            Locale::Uk => format!("Раптово зникає: {figurine}!"),
        }
    }

    /// C `fig_transform`: a figurine on the floor.
    pub fn figurine_becomes(mon: &str, then: Hides, locale: Locale) -> String {
        let then = then.text(locale);
        match locale {
            Locale::En => format!("You see a figurine transform into {mon}{then}!"),
            Locale::Uk => format!("Ви бачите, на що перетворюється статуетка: {mon}{then}!"),
        }
    }

    /// C `use_trap`.
    pub fn cant_set_trap(why: CantSetTrap, locale: Locale) -> String {
        use CantSetTrap as C;
        let (en, uk) = match why {
            C::WithoutHands => ("without hands", "без рук"),
            C::Stunned => ("while stunned", "у запамороченні"),
            C::Swallowed => ("while swallowed", "у чужому череві"),
            C::Engulfed => ("while engulfed", "у полоні"),
            C::Underwater => ("underwater", "під водою"),
            C::Levitating => ("while levitating", "під час левітації"),
            C::InWater => ("in water", "у воді"),
            C::InLava => ("in lava", "у лаві"),
            C::OnLadder => ("on the ladder", "на драбині"),
            C::OnStairs => ("on the stairs", "на сходах"),
            C::Here => ("here", "тут"),
            C::Midair => ("in midair", "у повітрі"),
            C::InCloud => ("in a cloud", "у хмарі"),
            C::InThisPlace => ("in this place", "у цьому місці"),
        };
        match locale {
            Locale::En => format!("You can't set a trap {en}!"),
            Locale::Uk => format!("Ви не можете ставити пастку {uk}!"),
        }
    }

    /// C `use_trap`: `whose` is `shk_your`.
    pub fn sets_trap(work: TrapWork, whose: &str, trap: &str, locale: Locale) -> String {
        match (locale, work) {
            (Locale::En, TrapWork::Resume) => format!("You resume setting {whose}{trap}."),
            (Locale::En, TrapWork::Begin) => format!("You begin setting {whose}{trap}."),
            (Locale::Uk, TrapWork::Resume) => {
                format!("Ви далі ставите {}.", trap_uk(trap))
            }
            (Locale::Uk, TrapWork::Begin) => format!("Ви починаєте ставити {}.", trap_uk(trap)),
        }
    }

    /// C `use_trap`: a poor rider.
    pub fn poor_reach_from(steed: &MonsterView, locale: Locale) -> String {
        let steed = mon_nam(steed, locale);
        match locale {
            Locale::En => format!("You aren't very skilled at reaching from {steed}."),
            Locale::Uk => format!("Ви не дуже вправно дотягуєтеся до землі верхи: {steed}."),
        }
    }

    /// C `use_trap`'s `y_n`.
    pub fn continue_attempt(trap: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Continue your attempt to set the {trap}?"),
            Locale::Uk => format!("Далі намагатися поставити {}?", trap_uk(trap)),
        }
    }

    /// C `use_trap`: the bear trap falls unarmed.
    pub fn you_drop_the_trap(trap: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You drop the {trap}!"),
            Locale::Uk => format!("Ви впускаєте {}!", trap_uk(trap)),
        }
    }

    /// C `set_trap`.
    pub fn you_finish_arming(trap: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You finish arming the {trap}."),
            Locale::Uk => format!("Ви споряджаєте {}.", trap_uk(trap)),
        }
    }

    /// C `set_trap`: no trap could be made.
    pub fn trap_setting_fails(locale: Locale) -> &'static str {
        tr(
            locale,
            (
                "Your trap setting attempt fails.",
                "Поставити пастку не вдається.",
            ),
        )
    }
}
