//! Texts of wielding, weapon skills and throwing (the `weapons` lane).

use nethacked_types::{Locale, Skill};

use crate::Messages;

mod blow;
mod forms;
mod gold;
mod gulp;
mod kill;
mod leash;
mod letgo;
mod objnam;
mod skip;
mod slippery;
mod steal;
mod throw;
mod unseen;
mod up;
mod wield;
pub use wield::EmptyHands;

pub use blow::BlowVerb;
pub use forms::{BodyBlow, Grip, SilverRings};
pub use gold::GoldThanks;
pub use gulp::GulpLine;
pub use slippery::Slipping;
pub use throw::BreakLine;
pub use up::TossUpHead;

/// Ukrainian skill names, in C order (`P_DAGGER` .. `P_RIDING`); bare hands
/// read "martial arts" for a martial artist (see [`Messages::skill_name`]).
const SKILL_NAMES_UK: [&str; 37] = [
    "кинджал",
    "ніж",
    "сокира",
    "кайло",
    "короткий меч",
    "палаш",
    "довгий меч",
    "дворучний меч",
    "шабля",
    "кийок",
    "булава",
    "моргенштерн",
    "ціп",
    "молот",
    "бойовий посох",
    "древкова зброя",
    "спис",
    "тризуб",
    "піка",
    "лук",
    "праща",
    "арбалет",
    "дротик",
    "сюрікен",
    "бумеранг",
    "батіг",
    "ріг єдинорога",
    "бойові заклинання",
    "цілющі заклинання",
    "заклинання віщування",
    "заклинання зачарування",
    "жрецькі заклинання",
    "заклинання втечі",
    "заклинання матерії",
    "рукопашний бій",
    "бій двома зброями",
    "верхова їзда",
];

impl Messages {
    /// C `P_NAME(skill)` (weapon.c): bare hands are "martial arts" for a
    /// hero with C's `martial_bonus()`.
    pub fn skill_name(skill: Skill, martial: bool, locale: Locale) -> &'static str {
        match locale {
            Locale::En => skill.name(martial),
            Locale::Uk if skill == Skill::BareHanded && martial => "бойові мистецтва",
            Locale::Uk => SKILL_NAMES_UK[skill as usize - 1],
        }
    }

    /// C `give_may_advance_msg` (weapon.c:78): `You_feel("more confident in
    /// your %sskills.")`, with "weapon ", "spell casting " or "fighting " by
    /// the skill's group, and nothing for `P_NONE` (a new slot).
    pub fn may_advance(skill: Option<Skill>, locale: Locale) -> String {
        let group = match skill {
            None => 0,
            Some(s) if s <= Skill::LAST_WEAPON => 1,
            Some(s) if s <= Skill::LAST_SPELL => 2,
            Some(_) => 3,
        };
        match locale {
            Locale::En => {
                let kind = ["", "weapon ", "spell casting ", "fighting "][group];
                format!("You feel more confident in your {kind}skills.")
            }
            Locale::Uk => {
                let kind = ["", " зброї", " чаклування", " бою"][group];
                format!("Ви почуваєтеся впевненіше у своїх навичках{kind}.")
            }
        }
    }

    /// C `handle_tip(TIP_ENHANCE)` (hack.c:1862).
    pub fn enhance_tip(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "(Tip: use the #enhance command to advance them.)",
            Locale::Uk => "(Порада: скористайтеся командою #enhance, щоб їх покращити.)",
        }
    }

    /// C `skill_advance` (weapon.c:1204): `You("are now %s skilled in
    /// %s.")`, "most" once the skill reaches its maximum, else "more".
    pub fn skill_advanced(most: bool, name: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let how = if most { "most" } else { "more" };
                format!("You are now {how} skilled in {name}.")
            }
            Locale::Uk if most => format!("Тепер ви якнайвправніші у навичці «{name}»."),
            Locale::Uk => format!("Тепер ви вправніші у навичці «{name}»."),
        }
    }

    /// C `enhance_weapon_skill` (weapon.c:1399): another skill can still be
    /// advanced.
    pub fn could_be_more_dangerous(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel you could be more dangerous!",
            Locale::Uk => "Ви відчуваєте, що могли б бути небезпечнішими!",
        }
    }
}
