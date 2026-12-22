//! The lines of the temple and the vault (cards T1 and V1): C priest.c
//! `intemple`, `priest_talk`, `pri_move` and `ghod_hitsu`; vault.c's guard.

use nethacked_types::Locale;

use crate::grammar::s_suffix;
use crate::Messages;

mod vault;
pub use vault::{GuardSays, VaultLine};

/// The god's three lines of `ghod_hitsu` (priest.c:850-861), by `rn2(3)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GodRoar {
    /// "%s roars in anger:  \"Thou shalt suffer!\""
    Suffer,
    /// "%s voice booms:  \"How darest thou harm my servant!\""
    Servant,
    /// "%s roars:  \"Thou dost profane my shrine!\""
    Profane,
}

/// What the priest says to a hero who offers her gold (priest.c:654-709).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriestThanks {
    /// "Thou shalt regret thine action!"
    Regret,
    /// "Cheapskate."
    Cheapskate,
    /// "I thank thee for thy contribution."
    Thanks,
    /// "Thou art indeed a pious individual."
    Pious,
    /// "I bestow upon thee a blessing."
    Blessing,
    /// "Thou hast been rewarded for thy devotion."
    Rewarded,
    /// "Thy selfless generosity is deeply appreciated."
    Selfless,
}

impl Messages {
    /// C `intemple` (priest.c:440): "%s intones:", the priest's name or "A
    /// nearby voice".
    pub fn intones(who: Option<&str>, locale: Locale) -> String {
        match (locale, who) {
            (Locale::En, Some(who)) => format!("{who} intones:"),
            (Locale::En, None) => "A nearby voice intones:".into(),
            (Locale::Uk, Some(who)) => format!("{who} урочисто промовляє:"),
            (Locale::Uk, None) => "Голос поблизу урочисто промовляє:".into(),
        }
    }

    /// C `intemple` (priest.c:462): "Pilgrim, you enter a %s place!", sacred
    /// or desecrated, spoken (`verbalize1`).
    pub fn pilgrim_enter(shrined: bool, locale: Locale) -> &'static str {
        match (locale, shrined) {
            (Locale::En, true) => "\"Pilgrim, you enter a sacred place!\"",
            (Locale::En, false) => "\"Pilgrim, you enter a desecrated place!\"",
            (Locale::Uk, true) => "«Прочанине, ти входиш у святе місце!»",
            (Locale::Uk, false) => "«Прочанине, ти входиш у осквернене місце!»",
        }
    }

    /// C `intemple` (priest.c:459): the Sanctum's priest to a hero he hates
    /// already, spoken.
    pub fn desecrate_by_presence(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"You desecrate this place by your presence!\"",
            Locale::Uk => "«Ти оскверняєш це місце своєю присутністю!»",
        }
    }

    /// C `intemple` (priest.c:476, 490): "You have a%s forbidding feeling...",
    /// " strange" when the temple is the hero's god's but she has sinned.
    pub fn forbidding_feeling(strange: bool, locale: Locale) -> &'static str {
        match (locale, strange) {
            (Locale::En, false) => "You have a forbidding feeling...",
            (Locale::En, true) => "You have a strange forbidding feeling...",
            (Locale::Uk, false) => "Вас охоплює гнітюче відчуття...",
            (Locale::Uk, true) => "Вас охоплює дивне гнітюче відчуття...",
        }
    }

    /// C `intemple` (priest.c:481, 490): "You experience %s sense of peace.",
    /// "a" for a devout hero, else "an unusual".
    pub fn sense_of_peace(devout: bool, locale: Locale) -> &'static str {
        match (locale, devout) {
            (Locale::En, true) => "You experience a sense of peace.",
            (Locale::En, false) => "You experience an unusual sense of peace.",
            (Locale::Uk, true) => "Ви відчуваєте спокій.",
            (Locale::Uk, false) => "Ви відчуваєте незвичний спокій.",
        }
    }

    /// C `intemple` (priest.c:506): an untended temple.
    pub fn eerie_feeling(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have an eerie feeling...",
            Locale::Uk => "Вас охоплює моторошне відчуття...",
        }
    }

    /// C `intemple` (priest.c:509): an untended temple.
    pub fn being_watched(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel like you are being watched.",
            Locale::Uk => "Ви відчуваєте, що за вами стежать.",
        }
    }

    /// C `intemple` (priest.c:512): "A shiver runs down your %s." with the
    /// humanoid's `body_part(SPINE)`.
    /// `spine` is `body_part(SPINE)`.
    pub fn shiver_runs_down(spine: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("A shiver runs down your {spine}."),
            Locale::Uk => "Дрож пробігає по вашому хребту.".into(),
        }
    }

    /// C `intemple` (priest.c:524): "A%s ghost appears next to you%c", "n
    /// enormous" for one of the first five ghosts, '!' for the first ten.
    pub fn ghost_appears(enormous: bool, bang: bool, locale: Locale) -> String {
        let end = if bang { '!' } else { '.' };
        match (locale, enormous) {
            (Locale::En, true) => format!("An enormous ghost appears next to you{end}"),
            (Locale::En, false) => format!("A ghost appears next to you{end}"),
            (Locale::Uk, true) => format!("Поруч із вами з'являється величезний привид{end}"),
            (Locale::Uk, false) => format!("Поруч із вами з'являється привид{end}"),
        }
    }

    /// C `intemple` (priest.c:528): an unseen ghost.
    pub fn sense_a_presence(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You sense a presence close by!",
            Locale::Uk => "Ви відчуваєте чиюсь присутність поруч!",
        }
    }

    /// C `intemple` (priest.c:532): the ghost frightens the hero.
    pub fn frightened_unable_to_move(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are frightened to death, and unable to move.",
            Locale::Uk => "Ви налякані до смерті й не можете поворухнутися.",
        }
    }

    /// C `intemple` (priest.c:535): the fright is over.
    pub fn regain_composure(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You regain your composure.",
            Locale::Uk => "Ви знову опановуєте себе.",
        }
    }

    /// C `pri_move` (priest.c:201): "Your displaced image doesn't fool %s!"
    pub fn displaced_image_no_fool(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your displaced image doesn't fool {who}!"),
            Locale::Uk => format!("Ваш зміщений образ не обманює {who}!"),
        }
    }

    /// C `priest_talk` (priest.c:578): a fleeing priest, or a minion who
    /// spurns a strayed hero.
    pub fn wants_nothing_to_do(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} doesn't want anything to do with you!"),
            Locale::Uk => format!("{who} не хоче мати з вами нічого спільного!"),
        }
    }

    /// C `priest_talk` (priest.c:592): "%s breaks out of %s reverie!"
    pub fn breaks_out_of_reverie(who: &str, his: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} breaks out of {his} reverie!"),
            Locale::Uk => format!("{who} виходить із задуми!"),
        }
    }

    /// C `priest_talk`'s `cranky_msg[n]` (priest.c:585-589), spoken.
    pub fn cranky_priest(n: u32, locale: Locale) -> &'static str {
        match (locale, n) {
            (Locale::En, 0) => "\"Thou wouldst have words, eh?  I'll give thee a word or two!\"",
            (Locale::En, 1) => "\"Talk?  Here is what I have to say!\"",
            (Locale::En, _) => "\"Pilgrim, I would speak no longer with thee.\"",
            (Locale::Uk, 0) => "«Слів захотів, еге ж?  Я дам тобі слово-два!»",
            (Locale::Uk, 1) => "«Поговорити?  Ось що я маю сказати!»",
            (Locale::Uk, _) => "«Прочанине, я більше не говоритиму з тобою.»",
        }
    }

    /// C `priest_talk` (priest.c:607): the priest of a desecrated temple,
    /// spoken.
    pub fn begone_desecratest(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"Begone!  Thou desecratest this holy place with thy presence.\"",
            Locale::Uk => "«Геть!  Ти оскверняєш це святе місце своєю присутністю.»",
        }
    }

    /// C `priest_talk` (priest.c:620): "%s gives you %s%s for an ale.", "one
    /// bit" for one coin, else "two bits"; a hallucinating hero's `currency`
    /// for the bits.
    pub fn gives_for_an_ale(who: &str, one: bool, hallu: Option<&str>, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let n = if one { "one" } else { "two" };
                let bits = hallu.unwrap_or(if one { "bit" } else { "bits" });
                format!("{who} gives you {n} {bits} for an ale.")
            }
            Locale::Uk => {
                let n = if one { "одну" } else { "дві" };
                let bits = hallu.unwrap_or(if one {
                    "монетку"
                } else {
                    "монетки"
                });
                format!("{who} дає вам {n} {bits} на ель.")
            }
        }
    }

    /// C `priest_talk` (priest.c:624).
    pub fn preaches_poverty(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} preaches the virtues of poverty."),
            Locale::Uk => format!("{who} проповідує чесноти бідності."),
        }
    }

    /// C `priest_talk` (priest.c:627).
    pub fn priest_not_interested(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} is not interested."),
            Locale::Uk => format!("{who} не зацікавлений."),
        }
    }

    /// C `priest_talk` (priest.c:649, 652): the request, with the base of the
    /// suggestion in debug mode.
    pub fn asks_contribution(who: &str, base: Option<i64>, locale: Locale) -> String {
        match (locale, base) {
            (Locale::En, Some(b)) => {
                format!("{who} asks you for a contribution for the temple (base {b}).")
            }
            (Locale::En, None) => format!("{who} asks you for a contribution for the temple."),
            (Locale::Uk, Some(b)) => format!("{who} просить у вас пожертву на храм (база {b})."),
            (Locale::Uk, None) => format!("{who} просить у вас пожертву на храм."),
        }
    }

    /// C `priest_talk` (priest.c:645): the question of `bribe`.
    pub fn offer_prompt(low: i64, high: i64, locale: Locale) -> String {
        match locale {
            Locale::En => format!("How much will you offer (suggested: {low} or {high})?"),
            Locale::Uk => format!("Скільки ви пожертвуєте (пропонується: {low} або {high})?"),
        }
    }

    /// C `priest_talk` (priest.c:656-708): what the priest says of the offer,
    /// spoken.
    pub fn priest_thanks(line: PriestThanks, locale: Locale) -> &'static str {
        use PriestThanks as T;
        match (locale, line) {
            (Locale::En, T::Regret) => "\"Thou shalt regret thine action!\"",
            (Locale::En, T::Cheapskate) => "\"Cheapskate.\"",
            (Locale::En, T::Thanks) => "\"I thank thee for thy contribution.\"",
            (Locale::En, T::Pious) => "\"Thou art indeed a pious individual.\"",
            (Locale::En, T::Blessing) => "\"I bestow upon thee a blessing.\"",
            (Locale::En, T::Rewarded) => "\"Thou hast been rewarded for thy devotion.\"",
            (Locale::En, T::Selfless) => "\"Thy selfless generosity is deeply appreciated.\"",
            (Locale::Uk, T::Regret) => "«Ти пошкодуєш про свій вчинок!»",
            (Locale::Uk, T::Cheapskate) => "«Скнара.»",
            (Locale::Uk, T::Thanks) => "«Дякую тобі за твою пожертву.»",
            (Locale::Uk, T::Pious) => "«Ти воістину побожна людина.»",
            (Locale::Uk, T::Blessing) => "«Я дарую тобі благословення.»",
            (Locale::Uk, T::Rewarded) => "«Тебе винагороджено за твою відданість.»",
            (Locale::Uk, T::Selfless) => "«Твою безкорисливу щедрість глибоко цінують.»",
        }
    }

    /// C `ghod_hitsu` (priest.c:852-860): the god of the shrine, `god`, before
    /// the lightning.
    pub fn god_roars(god: &str, roar: GodRoar, locale: Locale) -> String {
        match (locale, roar) {
            (Locale::En, GodRoar::Suffer) => {
                format!("{god} roars in anger:  \"Thou shalt suffer!\"")
            }
            (Locale::En, GodRoar::Servant) => format!(
                "{} voice booms:  \"How darest thou harm my servant!\"",
                s_suffix(god)
            ),
            (Locale::En, GodRoar::Profane) => {
                format!("{god} roars:  \"Thou dost profane my shrine!\"")
            }
            (Locale::Uk, GodRoar::Suffer) => format!("{god} гнівно реве: «Ти страждатимеш!»"),
            (Locale::Uk, GodRoar::Servant) => {
                format!("Голос {god} гримить: «Як смієш ти кривдити мого слугу!»")
            }
            (Locale::Uk, GodRoar::Profane) => {
                format!("{god} реве: «Ти оскверняєш мою святиню!»")
            }
        }
    }
}
