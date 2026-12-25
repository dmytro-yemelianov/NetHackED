//! The lines of blows with things that are no weapons: mirrors, corpses and
//! eggs (uhitm.c `hmon_hitmon_misc_obj`).

use nethacked_types::Locale;

use crate::grammar::the;
use crate::monnam::{mon_nam, MonsterView};
use crate::{t_monster, Messages};

/// Eggs that strike: how many, and the species in them if she knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EggBlow<'a> {
    pub cnt: u32,
    pub known: Option<&'a str>,
}

impl EggBlow<'_> {
    /// C `plur(cnt)`.
    fn plur(&self) -> &'static str {
        if self.cnt == 1 {
            ""
        } else {
            "s"
        }
    }

    /// "яйцем (тритон)", with the species she knows.
    fn uk(&self) -> String {
        let eggs = if self.cnt == 1 {
            "яйцем"
        } else {
            "яйцями"
        };
        match self.known {
            Some(name) => format!("{eggs} ({})", t_monster(name, Locale::Uk)),
            None => eggs.to_string(),
        }
    }
}

impl Messages {
    /// `mirror` is `ysimple_name`.
    // C: part of uhitm.c hmon_hitmon_misc_obj
    pub fn mirror_breaks(mirror: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You break {mirror}.  That's bad luck!"),
            Locale::Uk => format!("Ви розбиваєте {mirror}.  Це погана прикмета!"),
        }
    }

    /// `corpse` is `corpse_xname`, a petrifying one's.
    // C: part of uhitm.c hmon_hitmon_misc_obj
    pub fn hit_with_corpse(mon: &MonsterView, corpse: &str, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        match locale {
            Locale::En => format!("You hit {who} with {corpse}."),
            Locale::Uk => format!("Ви б'єте {who}, у руках у вас {corpse}."),
        }
    }

    /// Eggs that petrify.
    // C: part of uhitm.c hmon_hitmon_misc_obj
    pub fn hit_with_petrifying_eggs(mon: &MonsterView, eggs: EggBlow, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        if locale == Locale::Uk {
            let stone = match (eggs.known, eggs.cnt) {
                (Some(_), _) => "",
                (None, 1) => "скам'янливим ",
                (None, _) => "скам'янливими ",
            };
            return format!("Шльоп!  Ви влучаєте в {who} {stone}{}!", eggs.uk());
        }
        let (article, kind) = match (eggs.known, eggs.cnt) {
            (Some(name), _) => ("the", name),
            (None, 1) => ("a", "petrifying"),
            (None, _) => ("some", "petrifying"),
        };
        let s = eggs.plur();
        format!("Splat!  You hit {who} with {article} {kind} egg{s}!")
    }

    /// Ordinary eggs.
    // C: part of uhitm.c hmon_hitmon_misc_obj
    pub fn hit_with_eggs(mon: &MonsterView, eggs: EggBlow, locale: Locale) -> String {
        let who = mon_nam(mon, locale);
        if locale == Locale::Uk {
            return format!("Ви влучаєте в {who} {}.", eggs.uk());
        }
        let eggp = match (eggs.known, eggs.cnt) {
            (Some(name), _) => the(name),
            (None, 1) => "an".into(),
            (None, _) => "some".into(),
        };
        format!("You hit {who} with {eggp} egg{}.", eggs.plur())
    }

    /// `cnt` eggs turned into rocks.
    // C: part of uhitm.c hmon_hitmon_misc_obj
    pub fn eggs_not_alive(cnt: u32, locale: Locale) -> &'static str {
        match (locale, cnt) {
            (Locale::En, 1) => "The egg isn't alive any more...",
            (Locale::En, _) => "The eggs aren't alive any more...",
            (Locale::Uk, 1) => "Яйце вже не живе...",
            (Locale::Uk, _) => "Яйця вже не живі...",
        }
    }

    /// An egg that breaks.
    // C: part of uhitm.c hmon_hitmon_misc_obj
    pub fn egg_splat(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Splat!",
            Locale::Uk => "Шльоп!",
        }
    }
}
