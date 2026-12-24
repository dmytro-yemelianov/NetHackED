//! The lines of what a zap brings to life: zap.c `revive`, `unturn_dead`,
//! `unturn_you`, `stone_to_flesh_obj`, `create_polymon`; and of `cancel_monst`.

use nethacked_types::Locale;

use super::pick;
use crate::grammar::an;
use crate::monnam::{monnam_cap, MonsterView};
use crate::{capitalize_first, Messages};

impl Messages {
    /// C `revive`: `corpse` is `corpse_xname` with "The".
    pub fn twitches_feebly(corpse: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{corpse} twitches feebly."),
            Locale::Uk => format!("{corpse} ледь сіпається."),
        }
    }

    /// C `revive` for the hero: `whose` is `shk_your`, with its space.
    pub fn glows_iridescently(one_of: bool, whose: &str, corpse: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let one_of = if one_of { "one of " } else { "" };
                capitalize_first(&format!("{one_of}{whose}{corpse} glows iridescently."))
            }
            Locale::Uk => format!("{} переливається всіма барвами.", capitalize_first(corpse)),
        }
    }

    pub fn corpse_resuscitated(locale: Locale) -> &'static str {
        pick(locale, "A corpse is resuscitated.", "Якийсь труп ожив.")
    }

    pub fn drawn_into_its_body(ghost: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(ghost, locale);
        match locale {
            Locale::En => format!("{who} is suddenly drawn into its former body!"),
            Locale::Uk => format!("{who} раптом втягується у своє колишнє тіло!"),
        }
    }

    /// C `unturn_dead`: whose corpse it was, for [`Self::comes_alive`].
    pub fn whose_corpse(one_of: bool, whose: &str, corpse: &str, locale: Locale) -> String {
        match locale {
            Locale::En if one_of => format!("One of {whose}{corpse}"),
            Locale::En => capitalize_first(&format!("{whose}{corpse}")),
            Locale::Uk => capitalize_first(corpse),
        }
    }

    /// C `unturn_dead`: "It" when the corpse's glow was told just before;
    /// `form` is another species than the corpse's.
    pub fn comes_alive(
        what: Option<&str>,
        nonliving: bool,
        form: Option<&str>,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let what = what.unwrap_or("It");
                let verb = if nonliving {
                    "reanimates"
                } else {
                    "comes alive"
                };
                let form = form.map_or(String::new(), |f| format!(" as {}", an(f)));
                format!("{what} suddenly {verb}{form}!")
            }
            Locale::Uk => {
                let what = what.unwrap_or("Труп");
                let verb = if nonliving {
                    "підводиться"
                } else {
                    "оживає"
                };
                let form = form.map_or(String::new(), |f| {
                    format!(" (тепер це {})", crate::t_monster(f, locale))
                });
                format!("{what} раптом {verb}{form}!")
            }
        }
    }

    pub fn it_suddenly_appears(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} suddenly appears!"),
            Locale::Uk => format!("{who} раптом з'являється!"),
        }
    }

    /// C `unturn_you` of an undead hero; `feels` is `You_feel`'s opening.
    pub fn frightened_and_stunned(feels: &str, more: bool, locale: Locale) -> String {
        match (locale, more) {
            (Locale::En, false) => format!("{feels} frightened and stunned."),
            (Locale::En, true) => format!("{feels} frightened and even more stunned."),
            (Locale::Uk, false) => format!("{feels} переляк і приголомшення."),
            (Locale::Uk, true) => format!("{feels} переляк і ще більше приголомшення."),
        }
    }

    pub fn shudder_in_dread(locale: Locale) -> &'static str {
        pick(locale, "You shudder in dread.", "Ви здригаєтеся від жаху.")
    }

    /// C `cancel_monst` of a blind clay golem.
    pub fn light_headed(feels: &str, hallu: bool, locale: Locale) -> String {
        match (locale, hallu) {
            (Locale::En, false) => format!("{feels} light headed."),
            (Locale::En, true) => format!("{feels} dark headed."),
            (Locale::Uk, false) => format!("{feels} легкість у голові."),
            (Locale::Uk, true) => format!("{feels} темряву в голові."),
        }
    }

    pub fn amulet_hot_then_cools(locale: Locale) -> &'static str {
        pick(
            locale,
            "Your amulet grows hot for a moment, then cools.",
            "Ваш амулет на мить розжарюється, потім холоне.",
        )
    }

    /// C `create_polymon`: `material` is the word for the pile, with its
    /// space; `who` is `a_monnam`.
    pub fn objects_meld(material: &str, who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                format!("Some {material}objects meld, and {who} arises from the pile!")
            }
            Locale::Uk => format!("Якісь речі зливаються, і з купи постає {who}!"),
        }
    }

    /// C `stone_to_flesh_obj`: `meat_eater` for a hero who relishes it.
    pub fn smell_of_meat(meat_eater: bool, locale: Locale) -> &'static str {
        match meat_eater {
            false => pick(
                locale,
                "You smell the odor of meat.",
                "Ви чуєте запах м'яса.",
            ),
            true => pick(
                locale,
                "You smell a delicious smell.",
                "Ви чуєте смачний запах.",
            ),
        }
    }

    pub fn figurine_animates(golem: bool, locale: Locale) -> &'static str {
        match golem {
            false => pick(locale, "The figurine animates!", "Фігурка оживає!"),
            true => pick(
                locale,
                "The figurine turns to flesh and animates!",
                "Фігурка стає плоттю й оживає!",
            ),
        }
    }
}
