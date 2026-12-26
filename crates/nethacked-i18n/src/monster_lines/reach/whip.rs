//! The lines of apply.c `use_whip`.

use nethacked_types::Locale;

use crate::grammar::{an, s_suffix, the};
use crate::monnam::{a_monnam_cap, mon_nam, MonsterView};
use crate::monster_lines::dig::reach_uk;
use crate::monster_lines::trapfx::part_uk;
use crate::{surface_onto_uk, surface_uk, t_item, Messages};

/// What the whip does that names nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhipBlow {
    Miss,
    /// Inside an engulfer.
    NoRoom,
    /// Under water.
    Resistance,
    Splash,
    DeadHorse,
    SlipsFree,
    OutOfThePit,
    ThinAir,
    Snap,
}

/// What the whip winds round.
#[derive(Debug, Clone, Copy)]
pub enum WhipWrap<'a> {
    /// An object on the floor, `(name, surface)`.
    OnFloor(&'a str, &'a str),
    Boulder,
    /// Furniture.
    Something,
    Mon(&'a MonsterView),
    /// The weapon of a monster, its `yname`.
    Weapon(&'a str),
}

/// Where the weapon goes.
#[derive(Debug, Clone, Copy)]
pub enum Yank<'a> {
    /// To the `surface` where she stands.
    ToFloor(&'a str),
    /// Into her hand.
    Snatched,
    /// Out of the hand (its name) of the monster, to its feet.
    From(&'a MonsterView, &'a str),
}

impl Messages {
    /// C `use_whip` (apply.c:2955).
    pub fn whip_blow(blow: WhipBlow, locale: Locale) -> &'static str {
        use WhipBlow as W;
        match (locale, blow) {
            (Locale::En, W::Miss) => "You miss.",
            (Locale::En, W::NoRoom) => "There is not enough room to flick your bullwhip.",
            (Locale::En, W::Resistance) => "There is too much resistance to flick your bullwhip.",
            (Locale::En, W::Splash) => "You cause a small splash.",
            (Locale::En, W::DeadHorse) => "Why beat a dead horse?",
            (Locale::En, W::SlipsFree) => "The bullwhip slips free.",
            (Locale::En, W::OutOfThePit) => "You yank yourself out of the pit!",
            (Locale::En, W::ThinAir) => "You snap your whip through thin air.",
            (Locale::En, W::Snap) => "Snap!",
            (Locale::Uk, W::Miss) => "Ви промахуєтеся.",
            (Locale::Uk, W::NoRoom) => "Тут замало місця, щоб хльоснути батогом.",
            (Locale::Uk, W::Resistance) => "Опір завеликий, щоб хльоснути батогом.",
            (Locale::Uk, W::Splash) => "Ви здіймаєте невеличкий сплеск.",
            (Locale::Uk, W::DeadHorse) => "Навіщо бити мертвого коня?",
            (Locale::Uk, W::SlipsFree) => "Батіг зісковзує.",
            (Locale::Uk, W::OutOfThePit) => "Ви ривком витягаєте себе з ями!",
            (Locale::Uk, W::ThinAir) => "Ваш батіг ляскає в порожнечі.",
            (Locale::Uk, W::Snap) => "Лясь!",
        }
    }

    /// C `use_whip`: `ceiling` is what is above her.
    pub fn whip_flicks_a_bug(ceiling: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You flick a bug off of the {ceiling}."),
            Locale::Uk => format!("Ви збиваєте батогом жука зі {}.", reach_uk(ceiling)),
        }
    }

    /// C `use_whip`: she whips her steed.
    pub fn you_whip(steed: &MonsterView, locale: Locale) -> String {
        let steed = mon_nam(steed, locale);
        match locale {
            Locale::En => format!("You whip {steed}!"),
            Locale::Uk => format!("Ви шмагаєте батогом: {steed}!"),
        }
    }

    /// C `use_whip`: `foot` is C's `body_part(FOOT)`.
    pub fn whip_hits_your_foot(foot: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You hit your {foot} with your bullwhip."),
            Locale::Uk => format!("Ви б'єте батогом власну {}.", part_uk(foot)),
        }
    }

    /// C `use_whip`: slippery or fumbling hands.
    pub fn whip_slips_out(hand: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("The bullwhip slips out of your {hand}."),
            Locale::Uk => "Батіг вислизає з ваших рук.".into(),
        }
    }

    /// C `use_whip`: "You wrap your bullwhip around %s."
    pub fn you_wrap_your_whip(around: WhipWrap, locale: Locale) -> String {
        let what = match (locale, around) {
            (Locale::En, WhipWrap::OnFloor(what, surface)) => {
                format!("{} on the {surface}", an(what))
            }
            (Locale::En, WhipWrap::Boulder) => "a boulder".into(),
            (Locale::En, WhipWrap::Something) => "something".into(),
            (_, WhipWrap::Mon(mon)) => mon_nam(mon, locale),
            (_, WhipWrap::Weapon(what)) => what.to_string(),
            (Locale::Uk, WhipWrap::OnFloor(what, surface)) => {
                format!("{what} на {}", surface_uk(surface))
            }
            (Locale::Uk, WhipWrap::Boulder) => "валун".into(),
            (Locale::Uk, WhipWrap::Something) => "щось".into(),
        };
        match locale {
            Locale::En => format!("You wrap your bullwhip around {what}."),
            Locale::Uk => format!("Ваш батіг обвивається навколо: {what}."),
        }
    }

    /// C `use_whip`: a monster she had not spotted; `None`: she still does not.
    pub fn whip_finds(mon: Option<&MonsterView>, blind: bool, locale: Locale) -> String {
        let who = match (locale, mon) {
            (_, Some(mon)) => a_monnam_cap(mon, locale),
            (Locale::En, None) => "A monster".into(),
            (Locale::Uk, None) => "Якесь чудовисько".into(),
        };
        match (locale, blind) {
            (Locale::En, false) => format!("{who} is there that you couldn't see."),
            (Locale::En, true) => format!("{who} is there that you hadn't noticed."),
            (Locale::Uk, false) => format!("{who} тут, а ви й не бачили."),
            (Locale::Uk, true) => format!("{who} тут, а ви й не помітили."),
        }
    }

    /// C `use_whip`: the monster cannot let go; `hand` is C's `mon_hand`, `mhis`
    /// its owner. The mark is '!' when the curse was not known.
    pub fn whip_finds_it_welded(
        one: bool,
        (mhis, hand): (&str, &str),
        bknown: bool,
        locale: Locale,
    ) -> String {
        let mark = if bknown { '.' } else { '!' };
        match (locale, one) {
            (Locale::En, true) => format!("It is welded to {mhis} {hand}{mark}"),
            (Locale::En, false) => format!("They are welded to {mhis} {hand}{mark}"),
            (Locale::Uk, _) => format!("Зброя намертво прикипіла до руки{mark}"),
        }
    }

    /// C `use_whip`: she has disarmed the monster; `what` is the `yname` of
    /// the weapon, or the bare `cxname` for [`Yank::From`].
    pub fn you_yank(what: &str, to: Yank, locale: Locale) -> String {
        match (locale, to) {
            (Locale::En, Yank::ToFloor(surface)) => format!("You yank {what} to the {surface}!"),
            (Locale::En, Yank::Snatched) => format!("You snatch {what}!"),
            (Locale::En, Yank::From(mon, hand)) => {
                let whose = s_suffix(&mon_nam(mon, locale));
                format!("You yank {} from {whose} {hand}!", the(what))
            }
            (Locale::Uk, Yank::ToFloor(surface)) => {
                format!("Ви збиваєте на {}: {what}!", surface_onto_uk(surface))
            }
            (Locale::Uk, Yank::Snatched) => format!("Ви вихоплюєте: {what}!"),
            (Locale::Uk, Yank::From(mon, _)) => {
                format!("Ви вибиваєте зброю ({}): {what}!", mon_nam(mon, locale))
            }
        }
    }

    /// C `use_whip`: a cockatrice corpse in her bare hands.
    pub fn snatching_is_fatal(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Snatching {what} is a fatal mistake."),
            Locale::Uk => format!("Схопити голіруч ({what}) — фатальна помилка."),
        }
    }

    /// C `use_whip`: a monster without a weapon.
    pub fn you_flick_your_whip(mon: &MonsterView, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("You flick your bullwhip towards {who}."),
            Locale::Uk => format!("Ви хльоскаєте батогом у бік цілі: {who}."),
        }
    }
}

/// The killers of a hero who hits herself with what she applies, in
/// Ukrainian; `None` for any other.
pub(crate) fn whip_killer_uk(name: &str) -> Option<String> {
    if name == "a grappling hook" {
        return Some(t_item("grappling hook", Locale::Uk).to_string());
    }
    let own = ["killed himself with his ", "killed herself with her "];
    let tool = own.iter().find_map(|own| name.strip_prefix(own))?;
    Some(format!(
        "вбиває себе власним предметом: {}",
        t_item(tool, Locale::Uk)
    ))
}
