//! The lines of what a wand finds, lights or locks: detect.c `findit`,
//! read.c `litroom`, lock.c `doorlock`, zap.c `do_enlightenment_effect`.

use nethacked_types::Locale;

use super::pick;
use crate::Messages;

/// What `findit` counted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Revealed {
    pub sdoors: u32,
    pub scorrs: u32,
    pub traps: u32,
    pub mons: u32,
}

/// What the light of `litroom` falls on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LitField {
    /// C's `no_op`: it lasts a moment.
    Around {
        briefly: bool,
    },
    StillLit,
    EvenDarker,
    Darkness,
}

/// What a magic locking or opening does to a door.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoorMagic {
    Locks,
    SwingsShut,
    Reassembles,
    Assembles,
    Unlocks,
    /// Over a trap.
    Dissipates,
    /// On the Rogue level.
    PrimitiveDoorway,
    CloudDissipates,
    DoorwayVanishes,
}

impl Revealed {
    fn parts(self, locale: Locale) -> Vec<String> {
        let some = |n: u32, one: &str, many: &str| match n {
            0 => None,
            1 => Some(one.to_string()),
            n => Some(format!("{n} {many}")),
        };
        let parts = match locale {
            Locale::En => [
                some(self.sdoors, "a secret door", "secret doors"),
                some(self.scorrs, "a secret corridor", "secret corridors"),
                some(self.traps, "a trap", "traps"),
                some(self.mons, "a hidden monster", "hidden monsters"),
            ],
            Locale::Uk => [
                some(self.sdoors, "потаємні двері", "потаємних дверей"),
                some(self.scorrs, "потаємний хід", "потаємних ходів"),
                some(self.traps, "пастку", "пасток"),
                some(self.mons, "сховане чудовисько", "схованих чудовиськ"),
            ],
        };
        parts.into_iter().flatten().collect()
    }
}

impl Messages {
    /// C `findit`: `None` when it revealed nothing of these.
    pub fn you_reveal(found: Revealed, locale: Locale) -> Option<String> {
        let parts = found.parts(locale);
        let (last, before) = parts.split_last()?;
        let list = match (before.len(), locale) {
            (0, _) => last.clone(),
            (1, Locale::En) => format!("{} and {last}", before[0]),
            (_, Locale::En) => format!("{}, and {last}", before.join(", ")),
            (_, Locale::Uk) => format!("{} і {last}", before.join(", ")),
        };
        Some(match locale {
            Locale::En => format!("You reveal {list}!"),
            Locale::Uk => format!("Ви виявляєте {list}!"),
        })
    }

    /// C `findit`: monsters she cannot see; `kept` with others remembered.
    pub fn detect_unseen(n: u32, kept: bool, locale: Locale) -> String {
        match (locale, n) {
            (Locale::En, 1) => {
                let an = if kept { "another" } else { "an" };
                format!("You detect {an} unseen monster!")
            }
            (Locale::En, _) => {
                let other = if kept { " other" } else { "" };
                format!("You detect {n}{other} unseen monsters!")
            }
            (Locale::Uk, 1) => "Ви чуєте поруч невидиме чудовисько!".into(),
            (Locale::Uk, _) => format!("Ви чуєте поруч невидимих чудовиськ: {n}!"),
        }
    }

    pub fn less_paranoid(feels: &str, somewhat: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let some = if somewhat { "somewhat " } else { "" };
                format!("{feels} {some}less paranoid.")
            }
            Locale::Uk => format!("{feels}, що підозр поменшало."),
        }
    }

    pub fn dont_find_anything(locale: Locale) -> &'static str {
        pick(
            locale,
            "You don't find anything.",
            "Ви нічого не знаходите.",
        )
    }

    /// C `litroom` outside an engulfer, and in the dark.
    pub fn lit_field(what: LitField, locale: Locale) -> &'static str {
        match what {
            LitField::Around { briefly: true } => pick(
                locale,
                "A lit field briefly surrounds you!",
                "Вас на мить оточує поле світла!",
            ),
            LitField::Around { briefly: false } => pick(
                locale,
                "A lit field surrounds you!",
                "Вас оточує поле світла!",
            ),
            LitField::StillLit => pick(
                locale,
                "The ambient light seems dimmer.",
                "Навколо начебто тьмянішає.",
            ),
            LitField::EvenDarker => pick(
                locale,
                "It seems even darker in here than before.",
                "Тут начебто ще темніше, ніж було.",
            ),
            LitField::Darkness => pick(
                locale,
                "You are surrounded by darkness!",
                "Вас оточує темрява!",
            ),
        }
    }

    /// C `litroom` in an engulfer: `whose` is `s_suffix(Monnam)` and its
    /// stomach, or `Monnam` of one that shines (whirly) or glistens.
    pub fn engulfer_lit(who: &str, stomach: Option<&str>, whirly: bool, locale: Locale) -> String {
        match (locale, stomach) {
            (Locale::En, Some(stomach)) => {
                format!("{} {stomach} is lit.", crate::grammar::s_suffix(who))
            }
            (Locale::En, None) if whirly => format!("{who} shines briefly."),
            (Locale::En, None) => format!("{who} glistens."),
            (Locale::Uk, Some(_)) => format!("{who} осяюється зсередини."),
            (Locale::Uk, None) if whirly => format!("{who} на мить сяє."),
            (Locale::Uk, None) => format!("{who} виблискує."),
        }
    }

    /// C `light_hits_gremlin`: it cries, or she sees it recoil.
    pub fn gremlin_lit(who: &str, cries: Option<bool>, locale: Locale) -> String {
        let rest = match cries {
            Some(true) => pick(locale, "wails in agony!", "голосить від муки!"),
            Some(false) => pick(locale, "cries out in pain!", "кричить від болю!"),
            None => pick(locale, "recoils from the light!", "сахається світла!"),
        };
        format!("{who} {rest}")
    }

    /// C `doorlock`.
    pub fn door_magic(what: DoorMagic, locale: Locale) -> &'static str {
        match what {
            DoorMagic::Locks => pick(locale, "The door locks!", "Двері замикаються!"),
            DoorMagic::SwingsShut => pick(
                locale,
                "The door swings shut, and locks!",
                "Двері зачиняються й замикаються!",
            ),
            DoorMagic::Reassembles => pick(
                locale,
                "The broken door reassembles and locks!",
                "Виламані двері складаються докупи й замикаються!",
            ),
            DoorMagic::Assembles => pick(
                locale,
                "A cloud of dust springs up and assembles itself into a door!",
                "Здіймається хмара пороху і складається у двері!",
            ),
            DoorMagic::Unlocks => pick(locale, "The door unlocks!", "Двері відмикаються!"),
            DoorMagic::Dissipates => pick(
                locale,
                "A cloud of dust springs up in the doorway, but quickly dissipates.",
                "У проході здіймається хмара пороху, та швидко розвіюється.",
            ),
            DoorMagic::PrimitiveDoorway => pick(
                locale,
                "A cloud of dust springs up in the older, more primitive doorway.",
                "У старішому, простішому проході здіймається хмара пороху.",
            ),
            DoorMagic::CloudDissipates => pick(
                locale,
                "The cloud quickly dissipates.",
                "Хмара швидко розвіюється.",
            ),
            DoorMagic::DoorwayVanishes => pick(locale, "The doorway vanishes!", "Прохід зникає!"),
        }
    }

    /// C `doorlock` on the Rogue level: `You_hear("a swoosh.")`.
    pub fn hears_swoosh(you_hear: &str, locale: Locale) -> String {
        let what = pick(locale, "a swoosh.", "свист.");
        format!("{you_hear} {what}")
    }

    /// C `do_enlightenment_effect`: `You_feel("self-knowledgeable...")`.
    pub fn self_knowledgeable(feels: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{feels} self-knowledgeable..."),
            Locale::Uk => format!("{feels}, що пізнаєте себе..."),
        }
    }

    pub fn feeling_subsides(locale: Locale) -> &'static str {
        pick(locale, "The feeling subsides.", "Це відчуття минає.")
    }
}
