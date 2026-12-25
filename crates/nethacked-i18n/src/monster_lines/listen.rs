//! What a stethoscope tells and how a tipped hat is met (C apply.c, sounds.c).

use crate::{t_explain, Locale, Messages};

/// What `use_stethoscope` says without a monster to listen to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SteWords<'a> {
    Deaf,
    /// The name of her hand.
    NoFreeHand(&'a str),
    /// `Monnam` of the engulfer.
    Interferes(&'a str),
    /// `surface(u.ux, u.uy)`.
    Healthy(&'a str),
    Moved,
}

/// What she hears; each follows the opening of C `You_hear`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SteSound {
    Splashing,
    Hellfire,
    HeartBeat,
    Typing,
    /// Behind it is a secret door, or a passage.
    Hollow {
        door: bool,
    },
    /// "He's dead, Jim."
    Dead(DeadJim),
}

/// Who is dead, of the corpses a hallucinating hero listens to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeadJim {
    He,
    She,
    It,
    They,
    Statue,
}

/// A monster that she did not see as itself, with its `x_monnam`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoundOut<'a> {
    Hidden(&'a str),
    There(&'a str),
    /// What it looked like, and whether that is plural.
    Really(&'a str, bool, &'a str),
}

/// How a statue does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatueHealth {
    Fine,
    Extraordinary,
    Remarkable,
}

/// How the hero's hat is met; the names are `Monnam`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipLine<'a> {
    /// `helm_simple_name` of her own.
    Doffs(&'a str),
    NoOne {
        up: bool,
    },
    Lout,
    Ignored {
        unseen: bool,
    },
    Waves(&'a str),
    /// The name, "his" and the hat, which is cursed or not.
    Grasps(&'a str, &'a str, &'a str),
    Tips(&'a str, &'a str, &'a str),
    /// One or two of C's `reaction[]`.
    Rude(&'a str, usize, Option<usize>),
    NoResponse(&'a str),
}

impl Messages {
    // C: apply.c use_stethoscope
    pub fn stethoscope(line: SteWords, locale: Locale) -> String {
        use SteWords::*;
        match (locale, line) {
            (Locale::En, Deaf) => "You can't hear anything!".into(),
            (Locale::En, NoFreeHand(hand)) => format!("You have no free {hand}."),
            (Locale::En, Interferes(who)) => format!("{who} interferes."),
            (Locale::En, Healthy(surface)) => format!("The {surface} seems healthy enough."),
            (Locale::En, Moved) => "The invisible monster must have moved.".into(),
            (Locale::Uk, Deaf) => "Ви нічого не чуєте!".into(),
            (Locale::Uk, NoFreeHand(_)) => "У вас немає вільної руки.".into(),
            (Locale::Uk, Interferes(who)) => format!("{who} заважає."),
            (Locale::Uk, Healthy(surface)) => {
                format!("Тут усе начебто здорове: {}.", t_explain(surface, locale))
            }
            (Locale::Uk, Moved) => "Невидимий монстр, мабуть, пішов.".into(),
        }
    }

    /// C says it by `You()`, not by `You_hear()`.
    // C: apply.c use_stethoscope
    pub fn hears_nothing_special(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You hear nothing special.",
            Locale::Uk => "Ви не чуєте нічого особливого.",
        }
    }

    /// `hear` is the opening of C `You_hear`.
    // C: apply.c use_stethoscope, its_dead
    pub fn stethoscope_hears(hear: &str, sound: SteSound, locale: Locale) -> String {
        use SteSound::*;
        let what = match (locale, sound) {
            (Locale::En, Splashing) => "faint splashing.",
            (Locale::En, Hellfire) => "the crackling of hellfire.",
            (Locale::En, HeartBeat) => "your heart beat.",
            (Locale::En, Typing) => "a faint typing noise.",
            (Locale::En, Hollow { door: true }) => "a hollow sound.  This must be a secret door!",
            (Locale::En, Hollow { door: false }) => {
                "a hollow sound.  This must be a secret passage!"
            }
            (Locale::Uk, Splashing) => "тихий плескіт.",
            (Locale::Uk, Hellfire) => "потріскування пекельного вогню.",
            (Locale::Uk, HeartBeat) => "биття власного серця.",
            (Locale::Uk, Typing) => "тихий стукіт клавіш.",
            (Locale::Uk, Hollow { door: true }) => "порожній звук.  Це, певно, потайні двері!",
            (Locale::Uk, Hollow { door: false }) => "порожній звук.  Це, певно, потайний хід!",
            (_, Dead(who)) => return dead_jim(hear, who, locale),
        };
        format!("{hear} {what}")
    }

    // C: apply.c use_stethoscope
    pub fn stethoscope_finds(line: FoundOut, locale: Locale) -> String {
        use FoundOut::*;
        match (locale, line) {
            (Locale::En, Hidden(who)) => format!("There is {who} hidden there."),
            (Locale::En, There(who)) => format!("There is {who} there."),
            (Locale::En, Really(what, false, who)) => format!("That {what} is really {who}."),
            (Locale::En, Really(what, true, who)) => format!("Those {what} are really {who}."),
            (Locale::Uk, Hidden(who)) => format!("Там ховається {who}."),
            (Locale::Uk, There(who)) => format!("Там {who}."),
            (Locale::Uk, Really(what, _, who)) => format!("Насправді це не {what}, а {who}."),
        }
    }

    /// The corpse she listens to: on her square, one of them, and whether a
    /// healer finds that it will rise.
    // C: apply.c its_dead
    pub fn unfortunate_being(here: bool, one: bool, reviver: bool, locale: Locale) -> String {
        let (that, s, is) = match (here, one) {
            (true, true) => ("this", "", "is"),
            (false, true) => ("that", "", "is"),
            (true, false) => ("these", "s", "are"),
            (false, false) => ("those", "s", "are"),
        };
        match locale {
            Locale::En => {
                let mostly = if reviver { " mostly" } else { "" };
                format!("You determine that {that} unfortunate being{s} {is}{mostly} dead.")
            }
            Locale::Uk => {
                let mostly = if reviver { "майже " } else { "" };
                let who = if one {
                    "ця бідолашна істота"
                } else {
                    "ці бідолашні істоти"
                };
                let dead = if one { "мертва" } else { "мертві" };
                format!("Ви визначаєте, що {who} {mostly}{dead}.")
            }
        }
    }

    /// What a blind hero calls a statue: on her square, of a humanoid.
    // C: apply.c its_dead
    pub fn felt_statue(here: bool, humanoid: bool, locale: Locale) -> &'static str {
        match (locale, here, humanoid) {
            (Locale::En, true, true) => "This person",
            (Locale::En, false, true) => "That person",
            (Locale::En, true, false) => "This creature",
            (Locale::En, false, false) => "That creature",
            (Locale::Uk, _, true) => "Ця особа",
            (Locale::Uk, _, false) => "Ця істота",
        }
    }

    // C: apply.c its_dead
    pub fn statue_health(what: &str, how: StatueHealth, locale: Locale) -> String {
        let how = match (locale, how) {
            (Locale::En, StatueHealth::Fine) => "fine",
            (Locale::En, StatueHealth::Extraordinary) => "extraordinary",
            (Locale::En, StatueHealth::Remarkable) => "remarkable",
            (Locale::Uk, StatueHealth::Fine) => "чудове",
            (Locale::Uk, StatueHealth::Extraordinary) => "надзвичайне",
            (Locale::Uk, StatueHealth::Remarkable) => "разюче",
        };
        match locale {
            Locale::En => format!("{what} is in {how} health for a statue."),
            Locale::Uk => format!("{what}: як на статую, здоров\u{2bc}я {how}."),
        }
    }

    // C: sounds.c tiphat
    pub fn tip_hat(line: TipLine, locale: Locale) -> String {
        use TipLine::*;
        let react = |n: usize| {
            let en = ["curses", "gestures rudely", "gestures offensively"][n];
            let uk = ["лається", "робить грубий жест", "робить образливий жест"][n];
            if locale == Locale::En {
                en
            } else {
                uk
            }
        };
        match (locale, line) {
            (Locale::En, Doffs(hat)) => format!("You briefly doff your {hat}."),
            (Locale::En, NoOne { up: true }) => "There's no one up there.".into(),
            (Locale::En, NoOne { up: false }) => "There's no one down there.".into(),
            (Locale::En, Lout) => "The lout here doesn't acknowledge you...".into(),
            (Locale::En, Ignored { unseen: true }) => {
                "That unseen creature is ignoring you!".into()
            }
            (Locale::En, Ignored { unseen: false }) => "That creature is ignoring you!".into(),
            (Locale::En, Waves(who)) => format!("{who} waves."),
            (Locale::En, Grasps(who, his, hat)) => {
                format!("{who} grasps {his} {hat} but can't remove it.")
            }
            (Locale::En, Tips(who, his, hat)) => format!("{who} tips {his} {hat} in response."),
            (Locale::En, Rude(who, which, twice)) => {
                let twice = twice.map_or(String::new(), |n| format!(" and {}", react(n)));
                format!("{who} {}{twice} at you...", react(which))
            }
            (Locale::En, NoResponse(who)) => format!("{who} doesn't respond."),
            (Locale::Uk, Doffs(_)) => "Ви на мить знімаєте головний убір.".into(),
            (Locale::Uk, NoOne { up: true }) => "Там угорі нікого немає.".into(),
            (Locale::Uk, NoOne { up: false }) => "Там унизу нікого немає.".into(),
            (Locale::Uk, Lout) => "Тутешній невіглас вас не вітає...".into(),
            (Locale::Uk, Ignored { unseen: true }) => "Та невидима істота вас ігнорує!".into(),
            (Locale::Uk, Ignored { unseen: false }) => "Та істота вас ігнорує!".into(),
            (Locale::Uk, Waves(who)) => format!("{who} махає вам."),
            (Locale::Uk, Grasps(who, ..)) => {
                format!("{who} хапається за головний убір, але не може його зняти.")
            }
            (Locale::Uk, Tips(who, ..)) => format!("{who} у відповідь знімає головний убір."),
            (Locale::Uk, Rude(who, which, twice)) => {
                let twice = twice.map_or(String::new(), |n| format!(" і {}", react(n)));
                format!("{who} {}{twice} у ваш бік...", react(which))
            }
            (Locale::Uk, NoResponse(who)) => format!("{who} не відповідає."),
        }
    }

    /// C's prompt of `tiphat`.
    pub fn tip_hat_at_whom(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "At whom? (in what direction)",
            Locale::Uk => "До кого? (у якому напрямку)",
        }
    }
}

/// Variations on "He's dead, Jim."
// C: apply.c its_dead
fn dead_jim(hear: &str, who: DeadJim, locale: Locale) -> String {
    let dead = match (locale, who) {
        (Locale::En, DeadJim::He) => "He's dead",
        (Locale::En, DeadJim::She) => "She's dead",
        (Locale::En, DeadJim::It) => "It's dead",
        (Locale::En, DeadJim::They) => "They're dead",
        (Locale::En, DeadJim::Statue) => "You're both stoned",
        (Locale::Uk, DeadJim::He) => "Він мертвий",
        (Locale::Uk, DeadJim::She) => "Вона мертва",
        (Locale::Uk, DeadJim::It) => "Воно мертве",
        (Locale::Uk, DeadJim::They) => "Вони мертві",
        (Locale::Uk, DeadJim::Statue) => "Ви обоє кам\u{2bc}яні",
    };
    match locale {
        Locale::En => format!("{hear} a voice say, \"{dead}, Jim.\""),
        Locale::Uk => format!("{hear} голос: «{dead}, Джиме»."),
    }
}
