//! Monsters against monsters (C mhitm.c `fightm`, `mdisplacem`): a holder
//! under conflict lets the hero go, one monster pushes another aside.

use nethacked_types::Locale;

use crate::monnam::{mon_nam, monnam_cap, pronoun_gender, MonsterView};
use crate::Messages;

/// C `mhis(magr)` of "out of %s way", or "the" for a Rider (mhitm.c:233).
fn whose_way(magr: &MonsterView, rider: bool) -> &'static str {
    match rider {
        true => "the",
        false => pronoun_gender(magr, false).his(Locale::En),
    }
}

impl Messages {
    /// C `fightm` (mhitm.c:135): the monster that held the hero lets her go
    /// to fight its neighbour.
    pub fn releases_you(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} releases you!"),
            Locale::Uk => format!("{who} відпускає вас!"),
        }
    }

    /// C `mdisplacem` (mhitm.c:260): `magr` takes the square of `mdef`;
    /// `rider` is C's `is_rider(pa)`.
    pub fn moves_out_of_way(
        magr: &MonsterView,
        mdef: &MonsterView,
        rider: bool,
        locale: Locale,
    ) -> String {
        let (who, whom) = (monnam_cap(magr, locale), mon_nam(mdef, locale));
        match (locale, rider) {
            (Locale::En, _) => format!("{who} moves {whom} out of {} way!", whose_way(magr, rider)),
            (Locale::Uk, false) => format!("{who} відсуває {whom} зі свого шляху!"),
            (Locale::Uk, true) => format!("{who} відсуває {whom} з дороги!"),
        }
    }

    /// C `mdisplacem` (mhitm.c:232): `magr` tries to push a cockatrice
    /// aside with bare hands.
    pub fn tries_to_move_out_of_way(
        magr: &MonsterView,
        mdef: &MonsterView,
        rider: bool,
        locale: Locale,
    ) -> String {
        let (who, whom) = (monnam_cap(magr, locale), mon_nam(mdef, locale));
        match (locale, rider) {
            (Locale::En, _) => {
                format!(
                    "{who} tries to move {whom} out of {} way.",
                    whose_way(magr, rider)
                )
            }
            (Locale::Uk, false) => format!("{who} намагається відсунути {whom} зі свого шляху."),
            (Locale::Uk, true) => format!("{who} намагається відсунути {whom} з дороги."),
        }
    }

    /// C `mdisplacem` (mhitm.c:241, `brief_feeling` of mhitm.c:9): a pet
    /// turned to stone out of the hero's sight.
    pub fn peculiarly_sad_feeling(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have a peculiarly sad feeling for a moment, then it passes.",
            Locale::Uk => "На мить вам стає дивно сумно, та це минає.",
        }
    }
}

/// What the map showed where a mimic is (C `that_is_a_mimic`'s `fmtbuf`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MimicLook<'a> {
    /// "Wait!  That's %s!": nothing more is said of the look.
    Plain,
    /// "That %s actually is %s!": furniture, or a trapped chest, by C's
    /// `defsyms[]` explanation.
    Furniture(&'a str),
    /// "That %s is %s!", "Those %s are %s!": the simple name of the object.
    Object { name: &'a str, plural: bool },
    /// "Wait!  That %s is really %s!": C's `pmname` of the monster shown.
    Monster(&'a str),
}

/// What the hero attacks where no monster is (C `domove_fight_empty`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Futile<'a> {
    /// "thin air".
    ThinAir,
    /// Under water, a square without any: "nothing"; `solid` as C has it.
    Nothing { solid: bool },
    /// The same on the Plane of Water: "an air bubble", which is never solid.
    AirBubble,
    /// A boulder or a statue, already named ("a boulder").
    Object(&'a str),
    /// Solid terrain by C's `defsyms[]` explanation ("wall").
    Terrain(&'a str),
    /// "an unknown obstacle".
    Unknown,
}

const WAIT_EN: &str = "Wait!  ";
const WAIT_UK: &str = "Стривайте! ";

impl Messages {
    /// C `attack_checks` (uhitm.c:233): the hero bumps into a monster she
    /// cannot spot.
    pub fn wait_unseen_there(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Wait!  There's something there you can't see!",
            Locale::Uk => "Стривайте! Тут є щось, чого ви не бачите!",
        }
    }

    /// C `attack_checks` (uhitm.c:286): a hidden monster comes out before a
    /// hero who hallucinates; `name` is C's `l_monnam`, `None` for "it".
    pub fn hallu_hider_appears(tame: bool, name: Option<&str>, locale: Locale) -> String {
        let en = if tame { "tame" } else { "wild" };
        let uk = if tame { "свійська" } else { "дика" };
        match (locale, name) {
            (Locale::En, None) => format!("A {en} creature is present!"),
            (Locale::En, Some(name)) => format!("A {en} {name} appears!"),
            (Locale::Uk, None) => format!("Тут є {uk} істота!"),
            (Locale::Uk, Some(name)) => format!("З'являється {uk} істота: {name}!"),
        }
    }

    /// C `attack_checks` (uhitm.c:290): a hidden monster, to a blind hero or
    /// in water.
    pub fn wait_hidden_monster(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Wait!  There's a hidden monster there!",
            Locale::Uk => "Стривайте! Тут ховається чудовисько!",
        }
    }

    /// C `attack_checks` (uhitm.c:292): "Wait!  There's a snake hiding under
    /// a dagger!"; `who` is C's `l_monnam`, `None` for "something"; `obj` is
    /// the object's `doname`.
    pub fn wait_hiding_under(who: Option<&str>, obj: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let who = who.map_or_else(|| "something".to_string(), crate::an);
                format!("Wait!  There's {who} hiding under {obj}!")
            }
            Locale::Uk => {
                let who = who.unwrap_or("щось");
                format!("Стривайте! Під предметом ({obj}) ховається {who}!")
            }
        }
    }

    /// C `attack_checks` (uhitm.c:318): the question before the hero attacks
    /// a peaceful monster; `name` is C's `mon_nam`.
    pub fn really_attack(name: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Really attack {name}?"),
            Locale::Uk => format!("Справді атакувати: {name}?"),
        }
    }

    /// C `that_is_a_mimic` (uhitm.c:6272): what the mimic looked like, then
    /// `what` it is; `omit_wait` (C `MIM_OMIT_WAIT`) drops "Wait!  ".
    pub fn that_is_a_mimic(look: MimicLook, what: &str, omit_wait: bool, locale: Locale) -> String {
        let cap = |s: &str| crate::capitalize_first(s);
        let (wait, line) = match (locale, look) {
            (Locale::En, MimicLook::Plain) => (true, format!("That's {what}!")),
            (Locale::En, MimicLook::Furniture(expl)) => {
                (false, format!("That {expl} actually is {what}!"))
            }
            (Locale::En, MimicLook::Object { name, plural }) => {
                let (that, is) = if plural {
                    ("Those", "are")
                } else {
                    ("That", "is")
                };
                (false, format!("{that} {name} {is} {what}!"))
            }
            (Locale::En, MimicLook::Monster(pm)) => (true, format!("That {pm} is really {what}!")),
            (Locale::Uk, MimicLook::Plain) => (true, format!("Це {what}!")),
            (Locale::Uk, MimicLook::Furniture(expl)) => {
                let expl = cap(&crate::t_explain(expl, locale));
                (false, format!("{expl} насправді — {what}!"))
            }
            (Locale::Uk, MimicLook::Object { name, .. }) => {
                (false, format!("{} насправді — {what}!", cap(name)))
            }
            (Locale::Uk, MimicLook::Monster(pm)) => {
                let pm = cap(&crate::t_monster(pm, locale));
                (true, format!("{pm} насправді — {what}!"))
            }
        };
        let prefix = match locale {
            Locale::En => WAIT_EN,
            Locale::Uk => WAIT_UK,
        };
        match wait && !omit_wait {
            true => format!("{prefix}{line}"),
            false => line,
        }
    }

    /// C `that_is_a_mimic`'s `generic`: what a hero who cannot see calls the
    /// mimic.
    pub fn a_monster(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "a monster",
            Locale::Uk => "чудовисько",
        }
    }

    /// C `mfind0` (detect.c:1985): Warning makes the hero look again at a
    /// hidden monster.
    pub fn danger_sense(blind: bool, locale: Locale) -> &'static str {
        match (locale, blind) {
            (Locale::En, true) => "Your danger sense causes you to take a second to check nearby.",
            (Locale::En, false) => "Your danger sense causes you to take a second look close by.",
            (Locale::Uk, true) => "Чуття небезпеки змушує вас ще раз обмацати все поруч.",
            (Locale::Uk, false) => "Чуття небезпеки змушує вас ще раз роззирнутися поруч.",
        }
    }

    /// C `mfind0` (detect.c:2005): the hero finds a monster she cannot spot.
    pub fn feel_unseen_monster(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel an unseen monster!",
            Locale::Uk => "Ви відчуваєте невидиму істоту!",
        }
    }

    /// C `mfind0` (detect.c:2008): "You find a snake."; `name` is C's
    /// `y_monnam` or `a_monnam`.
    pub fn find_monster(name: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You find {name}."),
            Locale::Uk => format!("Ви знаходите: {name}."),
        }
    }

    /// C `domove_fight_empty` (hack.c:2318): the hero attacks where no
    /// monster is.
    pub fn attack_empty(what: Futile, locale: Locale) -> String {
        match (locale, what) {
            (Locale::En, Futile::ThinAir) => "You attack thin air.".into(),
            (Locale::En, Futile::Nothing { solid: false }) => "You attack nothing.".into(),
            (Locale::En, Futile::Nothing { solid: true }) => {
                "You harmlessly attack nothing.".into()
            }
            (Locale::En, Futile::AirBubble) => "You attack an air bubble.".into(),
            (Locale::En, Futile::Object(name)) => format!("You harmlessly attack {name}."),
            (Locale::En, Futile::Terrain(expl)) => {
                format!("You harmlessly attack {}.", crate::grammar::the(expl))
            }
            (Locale::En, Futile::Unknown) => "You harmlessly attack an unknown obstacle.".into(),
            (Locale::Uk, Futile::ThinAir) => "Ви атакуєте порожнечу.".into(),
            (Locale::Uk, Futile::Nothing { solid: false }) => "Ви атакуєте порожнечу.".into(),
            (Locale::Uk, Futile::Nothing { solid: true }) => "Ви марно атакуєте порожнечу.".into(),
            (Locale::Uk, Futile::AirBubble) => "Ви атакуєте бульбашку повітря.".into(),
            (Locale::Uk, Futile::Object(name)) => format!("Ви марно атакуєте: {name}."),
            (Locale::Uk, Futile::Terrain(expl)) => {
                format!("Ви марно атакуєте: {}.", crate::t_explain(expl, locale))
            }
            (Locale::Uk, Futile::Unknown) => "Ви марно атакуєте невідому перешкоду.".into(),
        }
    }

    /// C `domove_fight_empty` of a form that explodes.
    pub fn explode_at_empty(what: Futile, locale: Locale) -> String {
        let attack = Self::attack_empty(what, locale);
        match locale {
            Locale::En => {
                attack
                    .replacen("harmlessly", "futilely", 1)
                    .replacen("attack ", "explode at ", 1)
            }
            Locale::Uk => attack.replacen("атакуєте", "підриваєте", 1),
        }
    }
}
