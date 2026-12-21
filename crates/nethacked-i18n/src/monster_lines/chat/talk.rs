//! The lines of `#chat` (card C1: sounds.c `dochat`, and the lines of `domonnoise` that are
//! whole sentences of their own).

use nethacked_data::shop_tables::WALLTALK;
use nethacked_types::Locale;

use crate::monnam::{monnam_cap, MonsterView};
use crate::{an, Messages};

impl Messages {
    /// sounds.c:1264: "As %s, you cannot speak." with `an(pmname(youmonst.data))`.
    pub fn cannot_speak_as(form: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("As {}, you cannot speak.", an(form)),
            Locale::Uk => "У цій подобі ви не можете говорити.".into(),
        }
    }

    /// sounds.c:1269: `You_cant("speak.  You're choking!")`.
    pub fn cannot_speak_choking(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You can't speak.  You're choking!",
            Locale::Uk => "Ви не можете говорити.  Ви задихаєтеся!",
        }
    }

    /// sounds.c:1273: an engulfed hero.
    pub fn wont_hear_out_there(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "They won't hear you out there.",
            Locale::Uk => "Звідти вас не почують.",
        }
    }

    /// sounds.c:1299, 1384: "%s seems not to notice you." with `Monnam`.
    pub fn seems_not_to_notice(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} seems not to notice you."),
            Locale::Uk => format!("{who}, здається, вас не помічає."),
        }
    }

    /// sounds.c:1306: "They won't hear you %s there." up or down.
    pub fn wont_hear_up_down(up: bool, locale: Locale) -> &'static str {
        match (locale, up) {
            (Locale::En, true) => "They won't hear you up there.",
            (Locale::En, false) => "They won't hear you down there.",
            (Locale::Uk, true) => "Нагорі вас не почують.",
            (Locale::Uk, false) => "Унизу вас не почують.",
        }
    }

    /// sounds.c:1317: an ettin talks to itself.
    pub fn other_head_boring(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You discover that your other head makes boring conversation.",
            Locale::Uk => "Ви виявляєте, що ваша друга голова — нудний співрозмовник.",
        }
    }

    /// sounds.c:1321.
    pub fn talking_to_yourself(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Talking to yourself is a bad habit for a dungeoneer.",
            Locale::Uk => "Розмовляти з собою — погана звичка для дослідника підземель.",
        }
    }

    /// sounds.c:1337: `pline_The("%s seems not to notice you.", "statue")`.
    pub fn statue_seems_not_to_notice(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The statue seems not to notice you.",
            Locale::Uk => "Статуя, здається, вас не помічає.",
        }
    }

    /// sounds.c:1352.
    pub fn like_talking_to_a_wall(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "It's like talking to a wall.",
            Locale::Uk => "Наче розмовляєш зі стіною.",
        }
    }

    /// sounds.c:1368: `pline_The("wall %s", walltalk[i])`, hallucinating.
    pub fn wall_talks(i: usize, locale: Locale) -> String {
        let uk = match i {
            0 => "скаржиться на свою роботу.",
            1 => "розповідає вам кумедний анекдот!",
            2 => "ображає ваших предків!",
            3 => "посміюється.",
            4 => "весело регоче!",
            5 => "зневажає ваші дослідницькі зусилля.",
            6 => "радить вам пройти курс реабілітації...",
            _ => "здається, не зацікавлена.",
        };
        match locale {
            Locale::En => format!("The wall {}", WALLTALK[i]),
            Locale::Uk => format!("Стіна {uk}"),
        }
    }

    /// sounds.c:1394: "%s is eating noisily." with `Monnam`.
    pub fn eating_noisily(mon: &MonsterView, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} is eating noisily."),
            Locale::Uk => format!("{who} гучно їсть."),
        }
    }

    /// sounds.c:1402: "Any response%s%s %s.", ` from ` and `mon_nam` when she can spot it;
    /// "falls on deaf ears" for a humanoid hero, else "is inaudible".
    pub fn any_response(from: Option<&str>, humanoid: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let what = if humanoid {
                    "falls on deaf ears"
                } else {
                    "is inaudible"
                };
                let from = from.map(|who| format!(" from {who}")).unwrap_or_default();
                format!("Any response{from} {what}.")
            }
            Locale::Uk => {
                let what = if humanoid {
                    "падає на глухі вуха"
                } else {
                    "нечутна"
                };
                match from {
                    Some(who) => format!("Будь-яка відповідь ({who}) {what}."),
                    None => format!("Будь-яка відповідь {what}."),
                }
            }
        }
    }

    /// sounds.c:969-970, `MS_BONES`: "%s rattles noisily." and "You freeze for a moment."
    pub fn rattles_noisily(mon: &MonsterView, locale: Locale) -> [String; 2] {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => [
                format!("{who} rattles noisily."),
                "You freeze for a moment.".into(),
            ],
            Locale::Uk => [
                format!("{who} гучно торохтить кістками."),
                "Ви на мить завмираєте.".into(),
            ],
        }
    }

    /// sounds.c:1008, `MS_BOAST`: "%s boasts about %s gem collection." with `mhis`.
    pub fn boasts_gems(mon: &MonsterView, his: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} boasts about {his} gem collection."),
            Locale::Uk => format!("{who} хизується своєю колекцією самоцвітів."),
        }
    }
}
