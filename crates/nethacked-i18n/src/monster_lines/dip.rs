//! What becomes of a thing dipped into a potion (C potion.c `dodip`,
//! `potion_dip`, `dip_potion_explosion`; do_wear.c
//! `inaccessible_equipment`; steed.c `rider_cant_reach`).

use nethacked_types::{ItemClass, Locale};

use super::fountain::fingers_uk;
use crate::grammar::otense;
use crate::objnam::look_text_uk;
use crate::Messages;

/// A line of `potion_dip` that names nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PotionDipLine {
    /// The potion into itself.
    KleinBottle,
    /// `dip_potion_explosion`, for a hero who hears it, or a deaf one.
    BoomExplode,
    Explode,
    /// The mixture is gone, for a hero who sees it, or a blind one.
    GlowsAndEvaporates,
    Evaporates,
    TowelSoaks,
}

impl PotionDipLine {
    pub fn text(self, locale: Locale) -> &'static str {
        let (en, uk) = match self {
            Self::KleinBottle => (
                "That is a potion bottle, not a Klein bottle!",
                "Це пляшка для зілля, а не пляшка Клейна!",
            ),
            Self::BoomExplode => ("BOOM!  They explode!", "БА-БАХ!  Вони вибухають!"),
            Self::Explode => ("They explode!", "Вони вибухають!"),
            Self::GlowsAndEvaporates => (
                "The mixture glows brightly and evaporates.",
                "Суміш яскраво спалахує й випаровується.",
            ),
            Self::Evaporates => ("The mixture evaporates.", "Суміш випаровується."),
            Self::TowelSoaks => ("The towel soaks it up!", "Рушник усе вбирає!"),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }
}

/// How weapon oil helps (potion.c:2660).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LessWorn {
    Both,
    Rusty,
    Corroded,
}

fn tr(locale: Locale, en: String, uk: String) -> String {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

impl Messages {
    /// `dodip`'s name of her hands in the questions.
    pub fn your_hands(hands: &str, locale: Locale) -> String {
        let uk = match hands {
            "hands" => "ваші руки",
            _ => "ваші кінцівки",
        };
        let uk = uk.to_string();
        tr(locale, format!("your {hands}"), uk)
    }

    /// `getobj`'s word after `obuf` is chosen: "dip %s into".
    pub fn dip_what_into(obuf: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("dip {obuf} into"),
            format!("занурити ({obuf})"),
        )
    }

    pub fn cant_fit_hand(hand: &str, locale: Locale) -> String {
        let uk = match hand {
            "hand" => "рука",
            _ => "кінцівка",
        };
        tr(
            locale,
            format!("You can't fit your {hand} into the mouth of the bottle!"),
            format!("У горлечко пляшки не пролазить ваша {uk}!"),
        )
    }

    /// Diluted acid turns a lichen corpse orange; `who` is `The(cxname)`.
    pub fn lichen_turns(
        who: &str,
        plural: bool,
        blind: bool,
        diluted: bool,
        locale: Locale,
    ) -> String {
        let (en, uk) = match (blind, diluted) {
            (true, _) => ("wrinkled", "зморшки"),
            (false, true) => ("orange", "помаранчевий колір"),
            (false, false) => ("red", "червоний колір"),
        };
        tr(
            locale,
            format!("{who} {} {en} around the edges.", otense(plural, "turn")),
            format!("{who}: по краях проступає {uk}."),
        )
    }

    /// `potion` is `the(xname)` of the potion of sickness.
    pub fn forms_a_coating(potion: &str, one_of: bool, obj: &str, locale: Locale) -> String {
        let en = match one_of {
            true => format!("One of {potion}"),
            false => crate::capitalize_first(potion),
        };
        tr(
            locale,
            format!("{en} forms a coating on {obj}."),
            format!("{} вкриває {obj} плівкою.", crate::capitalize_first(potion)),
        )
    }

    pub fn coating_wears_off(obj: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("A coating wears off {obj}."),
            format!("Плівка сходить: {obj}."),
        )
    }

    pub fn potion_spills(fingers: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("The potion spills and covers your {fingers} with oil."),
            format!(
                "Зілля розливається й вкриває олією ваші {}.",
                fingers_uk(fingers)
            ),
        )
    }

    /// Oil that has nothing to mend; `who` is `Yname2`.
    pub fn oily_sheen(who: &str, plural: bool, blind: bool, locale: Locale) -> String {
        match (locale, blind) {
            (Locale::En, false) => {
                format!("{who} {} with an oily sheen.", otense(plural, "gleam"))
            }
            (Locale::En, true) => format!("{who} {} oily.", otense(plural, "feel")),
            (Locale::Uk, false) => format!("{who} вилискує олією."),
            (Locale::Uk, true) => format!("{who} на дотик масне."),
        }
    }

    pub fn less_worn(
        who: &str,
        plural: bool,
        blind: bool,
        what: LessWorn,
        locale: Locale,
    ) -> String {
        let (en, uk) = match what {
            LessWorn::Both => ("corroded and rusty", "іржі та корозії"),
            LessWorn::Rusty => ("rusty", "іржі"),
            LessWorn::Corroded => ("corroded", "корозії"),
        };
        let verb = otense(plural, if blind { "feel" } else { "are" });
        tr(
            locale,
            format!("{who} {verb} less {en}."),
            format!("{who}: {uk} поменшало."),
        )
    }

    pub fn lamp_is_full(who: &str, plural: bool, locale: Locale) -> String {
        tr(
            locale,
            format!("{who} {} full.", otense(plural, "are")),
            format!("{who}: уже повно."),
        )
    }

    pub fn fill_with_oil(what: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("You fill {what} with oil."),
            format!("Ви наливаєте олію: {what}."),
        )
    }

    /// A horn or an amethyst changes a potion: its look `old`, if she knew
    /// it, one `of_many`, and its new look, `None` when it clears.
    pub fn dipped_potion_turns(
        old: Option<&str>,
        of_many: bool,
        new: Option<&str>,
        locale: Locale,
    ) -> String {
        let look = |descr| look_text_uk(ItemClass::Potion, descr);
        match locale {
            Locale::En => {
                let old = old.map_or(String::new(), |old| format!("{old} "));
                let of_many = if of_many { " that you dipped into" } else { "" };
                let new = new.map_or("clears".into(), |new| format!("turns {new}"));
                format!("The {old}potion{of_many} {new}.")
            }
            Locale::Uk => {
                let old = old.map_or(String::new(), |old| format!(" ({})", look(old)));
                let new = match new {
                    None => "світлішає".into(),
                    Some(new) => format!("змінює вигляд: {}", look(new)),
                };
                let of_many = if of_many {
                    ", у яке ви занурили,"
                } else {
                    ""
                };
                format!("Зілля{old}{of_many} {new}.")
            }
        }
    }

    /// `hold_potion`'s `drop_fmt` of a mixture and, with `juggle`, of a
    /// potion that was changed.
    pub fn you_drop_potion(doname: &str, juggle: bool, locale: Locale) -> String {
        match (locale, juggle) {
            (Locale::En, false) => format!("You drop {doname}!"),
            (Locale::En, true) => format!("You juggle and drop {doname}!"),
            (Locale::Uk, false) => format!("У вас випадає {doname}!"),
            (Locale::Uk, true) => format!("Жонглюючи, ви впускаєте: {doname}!"),
        }
    }

    /// `need_to_take_off_outer_armor`; `verb` is "dip" or "grease".
    pub fn take_off_outer_armor(outer: &str, verb: &str, obj: &str, locale: Locale) -> String {
        let uk = match verb {
            "grease" => "змастити",
            _ => "занурити",
        };
        tr(
            locale,
            format!("You need to take off {outer} to {verb} {obj}."),
            format!("Щоб {uk} {obj}, треба зняти: {outer}."),
        )
    }

    pub fn rider_cant_reach(steed: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("You aren't skilled enough to reach from {steed}."),
            format!("Вам бракує вправності, щоб дотягнутися верхи ({steed})."),
        )
    }
}
