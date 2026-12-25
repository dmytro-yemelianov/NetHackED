//! The lines of a hero who fights in another form (C `uhitm.c`), except those
//! of what she takes in ([`super::gulp`]) and of what she steals
//! ([`super::steal`]).

use nethacked_types::Locale;

use crate::grammar::{cap_the, vtense};
use crate::monnam::MonsterView;
use crate::{Gait, Messages};

/// How the hero's own body strikes, C `hmonas`'s `verb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyBlow {
    Touch,
    Claws,
    Tentacles,
    Kick,
    HeadButt,
    Bite,
    Sting,
    Hit,
    /// A shade's claw, or a blow without a word of its own.
    Attack,
}

impl BodyBlow {
    /// C's word: what she does, and what passes through a shade.
    fn en(self) -> &'static str {
        match self {
            BodyBlow::Touch => "touch",
            BodyBlow::Claws => "claws",
            BodyBlow::Tentacles => "tentacles",
            BodyBlow::Kick => "kick",
            BodyBlow::HeadButt => "head butt",
            BodyBlow::Bite => "bite",
            BodyBlow::Sting => "sting",
            BodyBlow::Hit => "hit",
            BodyBlow::Attack => "attack",
        }
    }

    /// "Ви кусаєте" and "Ваш укус".
    fn uk(self) -> (&'static str, &'static str) {
        match self {
            BodyBlow::Touch => ("торкаєтеся", "Ваш дотик проходить"),
            BodyBlow::Claws => ("дряпаєте", "Ваші пазурі проходять"),
            BodyBlow::Tentacles => ("обвиваєте", "Ваші щупальця проходять"),
            BodyBlow::Kick => ("копаєте", "Ваш копняк проходить"),
            BodyBlow::HeadButt => ("буцаєте", "Ваш удар головою проходить"),
            BodyBlow::Bite => ("кусаєте", "Ваш укус проходить"),
            BodyBlow::Sting => ("жалите", "Ваше жало проходить"),
            BodyBlow::Hit => ("б'єте", "Ваш удар проходить"),
            BodyBlow::Attack => ("атакуєте", "Ваш удар проходить"),
        }
    }
}

/// C `hmonas`'s hold: what it says of the one held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grip {
    /// C `byhand`: a rope golem's choking.
    pub byhand: bool,
    /// Its victim needs no breath and has said so.
    pub unconcerned: bool,
}

/// Which of the hero's rings sear, C `silver_sears`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SilverRings {
    /// Known to be silver; `both` of them.
    Silver {
        both: bool,
    },
    /// Two of one unknown kind.
    Both,
    Left,
    Right,
}

impl Messages {
    /// C `do_attack` of a form without attacks.
    // C: uhitm.c do_attack
    pub fn no_way_to_attack(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have no way to attack monsters physically.",
            Locale::Uk => "У вас немає чим фізично атакувати чудовиськ.",
        }
    }

    /// C `hmonas`: "You bite the newt."; a claw "hits".
    // C: uhitm.c hmonas
    pub fn you_strike_with_body(blow: BodyBlow, whom: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You {} {whom}.", blow.en()),
            Locale::Uk => format!("Ви {} {whom}.", blow.uk().0),
        }
    }

    /// C `hmonas`: a mind flayer's tentacles.
    // C: uhitm.c hmonas
    pub fn your_tentacles_suck(whom: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your tentacles suck {whom}."),
            Locale::Uk => format!("Ваші щупальця висмоктують {whom}."),
        }
    }

    /// C `hmonas`: the body's blow at a shade.
    // C: uhitm.c hmonas
    pub fn body_passes_through(blow: BodyBlow, whom: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let pass = vtense(Some(blow.en()), "pass");
                format!("Your {} {pass} harmlessly through {whom}.", blow.en())
            }
            Locale::Uk => format!("{} крізь {whom}, не завдавши шкоди.", blow.uk().1),
        }
    }

    /// C `kick_monster`: a form's kick at a shade.
    // C: dokick.c kick_monster
    pub fn kick_passes_through(whom: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your kick passes harmlessly through {whom}."),
            Locale::Uk => format!("Ваш копняк проходить крізь {whom}, не завдавши шкоди."),
        }
    }

    /// C `hmonas`: a seducer's approach, `seen` by one with eyes; `engaging`
    /// when they are of one sex.
    // C: uhitm.c hmonas
    pub fn you_approach(seen: bool, engaging: bool, whom: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let act = if seen { "smile at" } else { "talk to" };
                let how = if engaging {
                    "engagingly"
                } else {
                    "seductively"
                };
                format!("You {act} {whom} {how}.")
            }
            Locale::Uk => {
                let act = if seen {
                    "усміхаєтеся до"
                } else {
                    "говорите до"
                };
                let how = if engaging {
                    "привітно"
                } else {
                    "звабливо"
                };
                format!("Ви {how} {act} {whom}.")
            }
        }
    }

    /// C `hmonas`'s hug at a shade that it harms; `end` is C's `exclam`.
    // C: uhitm.c hmonas
    pub fn you_hug_shade(byhand: bool, whom: &str, end: &str, locale: Locale) -> String {
        match (locale, byhand) {
            (Locale::En, true) => format!("You grasp {whom}{end}"),
            (Locale::En, false) => format!("You hug {whom}{end}"),
            (Locale::Uk, true) => format!("Ви стискаєте {whom}{end}"),
            (Locale::Uk, false) => format!("Ви обіймаєте {whom}{end}"),
        }
    }

    /// C `hmonas`'s hug that a shade does not feel.
    // C: uhitm.c hmonas
    pub fn hug_passes_through(byhand: bool, whom: &str, locale: Locale) -> String {
        match (locale, byhand) {
            (Locale::En, true) => format!("Your grasp passes harmlessly through {whom}."),
            (Locale::En, false) => format!("Your hug passes harmlessly through {whom}."),
            (Locale::Uk, true) => format!("Ваша хватка проходить крізь {whom}, не завдавши шкоди."),
            (Locale::Uk, false) => {
                format!("Ваші обійми проходять крізь {whom}, не завдавши шкоди.")
            }
        }
    }

    /// C `hmonas`: `who` (C's `Monnam`), whom she holds, "is being crushed."
    // C: uhitm.c hmonas
    pub fn is_being_squeezed(who: &str, how: Grip, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let what = if how.byhand { "throttled" } else { "crushed" };
                let calm = match how.unconcerned {
                    true => " but doesn't seem concerned",
                    false => "",
                };
                format!("{who} is being {what}{calm}.")
            }
            Locale::Uk => {
                let what = if how.byhand {
                    "душите"
                } else {
                    "чавите"
                };
                let calm = match how.unconcerned {
                    true => ", але це, схоже, не турбує",
                    false => "",
                };
                format!("{who}: ви {what}{calm}.")
            }
        }
    }

    /// C `hmonas`: her hug takes hold.
    // C: uhitm.c hmonas
    pub fn you_grab(whom: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You grab {whom}!"),
            Locale::Uk => format!("Ви хапаєте {whom}!"),
        }
    }

    /// C `hmonas`: an engulfer cannot close around a shade.
    // C: uhitm.c hmonas
    pub fn surrounding_is_harmless(whom: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your attempt to surround {whom} is harmless."),
            Locale::Uk => format!("Ваша спроба оточити {whom} не завдає шкоди."),
        }
    }

    /// C `explum`: `who` (C's `Monnam`) in the flash of a light, `blinded`
    /// by a yellow one or addled by a black one.
    // C: uhitm.c explum
    pub fn flash_hits(who: &str, blinded: bool, locale: Locale) -> String {
        match (locale, blinded) {
            (Locale::En, true) => format!("{who} is blinded by your flash of light!"),
            (Locale::En, false) => format!("{who} is affected by your flash of light!"),
            (Locale::Uk, true) => format!("Ваш спалах світла засліплює: {who}!"),
            (Locale::Uk, false) => format!("Ваш спалах світла вражає: {who}!"),
        }
    }

    /// C `damageum`: she killed her pet out of her sight.
    // C: uhitm.c damageum
    pub fn embarrassed(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel embarrassed for a moment.",
            Locale::Uk => "На мить вам стає ніяково.",
        }
    }

    /// C `demonpet`.
    // C: uhitm.c demonpet
    pub fn hellp_arrives(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Some hell-p has arrived!",
            Locale::Uk => "Прибула пекельна підмога!",
        }
    }

    /// C `silver_sears`, of the rings on her bare hands.
    // C: weapon.c silver_sears
    pub fn silver_rings_sear(rings: SilverRings, whom: &str, locale: Locale) -> String {
        use SilverRings as S;
        let both = matches!(rings, S::Silver { both: true } | S::Both);
        match locale {
            Locale::En => {
                let kind = match rings {
                    S::Silver { .. } => "silver ",
                    S::Both => "",
                    S::Left => "left ",
                    S::Right => "right ",
                };
                let ring = if both { "rings sear" } else { "ring sears" };
                format!("Your {kind}{ring} {whom}!")
            }
            Locale::Uk => {
                let kind = match rings {
                    S::Silver { both: true } => "срібні ",
                    S::Silver { both: false } => "срібний ",
                    S::Both => "",
                    S::Left => "лівий ",
                    S::Right => "правий ",
                };
                let ring = if both {
                    "персні обпікають"
                } else {
                    "перстень обпікає"
                };
                let your = if both { "Ваші" } else { "Ваш" };
                format!("{your} {kind}{ring} {whom}!")
            }
        }
    }

    /// C `hmon_hitmon_stagger`: the verb is of its gait.
    // C: uhitm.c hmon_hitmon_stagger
    pub fn staggers_from_strike(mon: &MonsterView, gait: Gait, locale: Locale) -> String {
        let line = Messages::mon_staggers(mon, gait, false, locale);
        let line = line.trim_end_matches('.');
        match locale {
            Locale::En => format!("{line} from your powerful strike!"),
            Locale::Uk => format!("{line} від вашого могутнього удару!"),
        }
    }

    /// C `hmon_hitmon_jousting`; `end` is C's `exclam`, or a full stop.
    // C: uhitm.c hmon_hitmon_jousting
    pub fn you_joust(whom: &str, end: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You joust {whom}{end}"),
            Locale::Uk => format!("Ви тараните списом {whom}{end}"),
        }
    }

    /// C `hmon_hitmon_jousting`: `lance` (C's `Yname2`) is gone.
    // C: uhitm.c hmon_hitmon_jousting
    pub fn lance_shatters(lance: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{lance} shatters on impact!"),
            Locale::Uk => format!("{lance} розлітається від удару!"),
        }
    }

    /// C `shade_miss`'s "attack", what has no name of its own.
    // C: uhitm.c shade_miss
    pub fn blow_at_shade(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "attack",
            Locale::Uk => "удар",
        }
    }

    /// C `shade_miss`: `what`, thrown or `whose`, passes through `target`.
    // C: uhitm.c shade_miss
    pub fn passes_through_shade(
        whose: Option<&str>,
        what: &str,
        target: &str,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let pass = vtense(Some(what), "pass");
                let who = match whose {
                    Some(w) => format!("{w} {what}"),
                    None => cap_the(what),
                };
                format!("{who} {pass} harmlessly through {target}.")
            }
            Locale::Uk => format!("{what}: проходить крізь {target}, не завдавши шкоди."),
        }
    }

    /// C `hmon_hitmon_do_hit`: a stone at a body that passes through rock.
    // C: uhitm.c hmon_hitmon_do_hit
    pub fn stone_does_no_harm(locale: Locale) -> &'static str {
        match locale {
            Locale::En => " but does no harm.",
            Locale::Uk => ", але не завдає шкоди.",
        }
    }

    /// C `itsstuck` (monmove.c:1056): she holds `who`.
    pub fn cannot_escape_from_you(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} cannot escape from you!"),
            Locale::Uk => format!("{who} не може від вас вирватися!"),
        }
    }
}
