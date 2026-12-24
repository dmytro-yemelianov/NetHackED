//! The lines of a mirror: apply.c `use_mirror`.

use nethacked_types::Locale;

use crate::grammar::{an, s_suffix};
use crate::monnam::{monverbself, Sex};
use crate::{capitalize_first, Messages};

fn pick(locale: Locale, en: &'static str, uk: &'static str) -> &'static str {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

/// What she sees of herself in the mirror.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MirrorSelf {
    /// A vampire.
    NoReflection,
    /// An umber hulk.
    NotLikeYou,
    /// She is sick.
    Peaked,
    /// She is weak from hunger.
    Undernourished,
    /// C `beautiful()`.
    As(&'static str),
}

impl Messages {
    /// `mirror` is C's `simpleonames`, here and below.
    pub fn mirror_fogs_up(mirror: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The {mirror} fogs up and doesn't reflect!"),
            Locale::Uk => format!("{} запотіває і не відбиває!", capitalize_first(mirror)),
        }
    }

    pub fn cant_see_your_face(uvisage: &str, face: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You can't see your {uvisage} {face}."),
            Locale::Uk => "Ви не бачите свого обличчя.".into(),
        }
    }

    pub fn stiffen_under_your_gaze(locale: Locale) -> &'static str {
        pick(
            locale,
            "You stiffen momentarily under your gaze.",
            "Ви на мить ціпенієте під власним поглядом.",
        )
    }

    /// `hallu`: the mirror, for a hero who hallucinates.
    pub fn frozen_yourself(hallu: Option<&str>, locale: Locale) -> String {
        match (locale, hallu) {
            (Locale::En, Some(mirror)) => format!("Yow!  The {mirror} stares back!"),
            (Locale::En, None) => "Yikes!  You've frozen yourself!".into(),
            (Locale::Uk, Some(mirror)) => format!("Ой! Воно дивиться у відповідь: {mirror}!"),
            (Locale::Uk, None) => "Ой! Ви самі себе заціпили!".into(),
        }
    }

    pub fn mirror_self(look: MirrorSelf, locale: Locale) -> String {
        let (en, uk) = match look {
            MirrorSelf::NoReflection => {
                ("You don't have a reflection.", "Ви не маєте відображення.")
            }
            MirrorSelf::NotLikeYou => (
                "Huh?  That doesn't look like you!",
                "Га? Це на вас не схоже!",
            ),
            MirrorSelf::Peaked => ("You look peaked.", "Ви маєте хворобливий вигляд."),
            MirrorSelf::Undernourished => {
                ("You look undernourished.", "Ви маєте виснажений вигляд.")
            }
            MirrorSelf::As(visage) => {
                return match locale {
                    Locale::En => format!("You look as {visage} as ever."),
                    Locale::Uk => "Ви маєте такий самий вигляд, як завжди.".into(),
                }
            }
        };
        pick(locale, en, uk).into()
    }

    /// `form` is C's `pmname` of her form.
    pub fn mirror_look_like(form: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You look like {}.", an(form)),
            Locale::Uk => format!("Ви схожі на таке: {}.", crate::t_monster(form, locale)),
        }
    }

    /// `whose` is the engulfer.
    pub fn reflect_insides(whose: &str, stomach: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You reflect {} {stomach}.", s_suffix(whose)),
            Locale::Uk => format!("Ви відбиваєте нутрощі: {whose}."),
        }
    }

    pub fn reflect_water(hallu: bool, locale: Locale) -> &'static str {
        match hallu {
            true => pick(
                locale,
                "You give the fish a chance to fix their makeup.",
                "Ви даєте рибам нагоду поправити макіяж.",
            ),
            false => pick(
                locale,
                "You reflect the murky water.",
                "Ви відбиваєте каламутну воду.",
            ),
        }
    }

    /// `what` is C's `surface` or `ceiling`.
    pub fn reflect_the(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You reflect the {what}."),
            Locale::Uk => format!(
                "Дзеркало дістає лише до {}.",
                crate::monster_lines::dig::reach_uk(what)
            ),
        }
    }

    pub fn too_tired_to_look(who: &str, mirror: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} is too tired to look at your {mirror}."),
            Locale::Uk => format!("{who} надто втомлено, щоб дивитися на ваше: {mirror}."),
        }
    }

    pub fn cant_see_right_now(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} can't see anything right now."),
            Locale::Uk => format!("{who} зараз нічого не бачить."),
        }
    }

    pub fn fails_to_notice(who: &str, mirror: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} fails to notice your {mirror}."),
            Locale::Uk => format!("{who} не помічає ваше: {mirror}."),
        }
    }

    pub fn too_far_in_the_dark(who: &str, sex: Sex, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let line = monverbself(who, "are", Some("too far away to see"), sex);
                format!("{line} in the dark.")
            }
            Locale::Uk => format!("{who} надто далеко, щоб побачити себе в темряві."),
        }
    }

    pub fn has_no_reflection(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} doesn't have a reflection."),
            Locale::Uk => format!("{who} не має відображення."),
        }
    }

    pub fn frozen_by_reflection(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} is frozen by its reflection."),
            Locale::Uk => format!("{who} ціпеніє від свого відображення."),
        }
    }

    /// `hear` is `You_hear`'s opening.
    pub fn hear_it_stop_moving(hear: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{hear} something stop moving."),
            Locale::Uk => format!("{hear}, як щось перестає рухатися."),
        }
    }

    pub fn confuses_itself(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} confuses itself!"),
            Locale::Uk => format!("{who} бентежить само себе!"),
        }
    }

    pub fn admires_itself(who: &str, sex: Sex, mirror: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let line = monverbself(who, "admire", None, sex);
                format!("{line} in your {mirror}.")
            }
            Locale::Uk => format!("{who} милується собою, а ви тримаєте {mirror}."),
        }
    }

    pub fn takes_the_mirror(sex: Sex, locale: Locale) -> String {
        let he = capitalize_first(sex.he(locale));
        match locale {
            Locale::En => format!("{he} takes it!"),
            Locale::Uk => format!("{he} забирає його!"),
        }
    }

    pub fn steals_your_mirror(mirror: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("It steals your {mirror}!"),
            Locale::Uk => format!("Воно краде у вас {mirror}!"),
        }
    }

    pub fn no_obvious_reaction(whom: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You discern no obvious reaction from {whom}."),
            Locale::Uk => format!("Ви не помічаєте, щоб реагувало: {whom}."),
        }
    }

    /// `feels` is `You_feel`'s opening.
    pub fn silly_gesturing(feels: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                format!("{feels} a bit silly gesturing the mirror in that direction.")
            }
            Locale::Uk => format!("{feels} себе трохи по-дурному, махаючи туди дзеркалом."),
        }
    }

    pub fn frightened_by_reflection(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} is frightened by its reflection."),
            Locale::Uk => format!("{who} лякається свого відображення."),
        }
    }

    pub fn seems_not_to_notice_reflection(who: &str, his: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} doesn't seem to notice {his} reflection."),
            Locale::Uk => format!("{who}, здається, не помічає свого відображення."),
        }
    }

    pub fn ignores_reflection(who: &str, his: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} ignores {his} reflection."),
            Locale::Uk => format!("{who} не зважає на своє відображення."),
        }
    }
}
