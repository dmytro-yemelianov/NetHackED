//! Which role, race, gender and alignment go together, and which the filter leaves: the tests
//! of role.c on the four picks. The draws are the engine's.

use nethacked_types::Alignment;

use crate::choice::{CharacterPicks, Pick, RoleFilter};
use crate::role_tables::{race_stats, role_stats, RoleStats};
use crate::roles::{Allowed, Gender, RaceId, RoleId};

/// C `genders[]` that a hero can have (`ROLE_GENDERS`).
pub const GENDERS: [Gender; 2] = [Gender::Male, Gender::Female];
/// C `aligns[]` that a hero can have (`ROLE_ALIGNS`).
pub const ALIGNS: [Alignment; 3] = [Alignment::Lawful, Alignment::Neutral, Alignment::Chaotic];
/// C `races[]`.
pub const RACE_IDS: [RaceId; 5] = [
    RaceId::Human,
    RaceId::Elf,
    RaceId::Dwarf,
    RaceId::Gnome,
    RaceId::Orc,
];

impl<T: Copy> Pick<T> {
    /// The pick made; `None` for C's `ROLE_NONE` and `ROLE_RANDOM` (`< 0`).
    pub fn is(self) -> Option<T> {
        match self {
            Pick::Is(x) => Some(x),
            _ => None,
        }
    }
}

/// C `genders[].adj`.
pub fn gender_adj(gender: Gender) -> &'static str {
    match gender {
        Gender::Male => "male",
        Gender::Female => "female",
    }
}

/// C `aligns[].adj`.
pub fn align_adj(align: Alignment) -> &'static str {
    match align {
        Alignment::Lawful => "lawful",
        Alignment::Neutral => "neutral",
        _ => "chaotic",
    }
}

/// C `roles[]` of a role.
pub fn stats_of(role: RoleId) -> &'static RoleStats {
    role_stats(&format!("{role:?}")).expect("every RoleId has a C role")
}

/// A role, race, gender and alignment, each picked or open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Parts {
    pub role: Option<RoleId>,
    pub race: Option<RaceId>,
    pub gend: Option<Gender>,
    pub align: Option<Alignment>,
}

/// Whether what `allow` has goes with the picked parts.
fn fits(allow: &Allowed, p: &Parts) -> bool {
    let races = |r: RaceId| r.allowed().races.iter().any(|m| allow.races.contains(m));
    p.race.is_none_or(races)
        && p.gend.is_none_or(|g| allow.genders.contains(&g))
        && p.align.is_none_or(|a| allow.aligns.contains(&a))
}

// C: role.c validrace
pub fn validrace(role: RoleId, race: RaceId) -> bool {
    let race = Some(race);
    fits(
        &role.allowed(),
        &Parts {
            race,
            ..Parts::default()
        },
    )
}

// C: role.c validgend
pub fn validgend(role: RoleId, race: RaceId, gend: Gender) -> bool {
    role.allowed().genders.contains(&gend) && race.allowed().genders.contains(&gend)
}

// C: role.c validalign
pub fn validalign(role: RoleId, race: RaceId, align: Alignment) -> bool {
    role.allowed().aligns.contains(&align) && race.allowed().aligns.contains(&align)
}

impl RoleFilter {
    /// Whether the role of `p` goes with its race, gender and alignment; an open one: whether
    /// any role does.
    // C: role.c ok_role
    pub fn ok_role(&self, p: Parts) -> bool {
        let ok = |r: &RoleId| !self.roles.contains(r) && fits(&r.allowed(), &p);
        p.role
            .map_or_else(|| RoleId::ALL.iter().any(ok), |r| ok(&r))
    }

    // C: role.c ok_race
    pub fn ok_race(&self, p: Parts) -> bool {
        let others = Parts { race: None, ..p };
        let ok = |r: &RaceId| {
            !self.races.contains(r)
                && p.role.is_none_or(|role| validrace(role, *r))
                && fits(&r.allowed(), &others)
        };
        p.race.map_or_else(|| RACE_IDS.iter().any(ok), |r| ok(&r))
    }

    /// C's test does not look at the alignment.
    // C: role.c ok_gend
    pub fn ok_gend(&self, p: Parts) -> bool {
        let ok = |g: &Gender| {
            !self.genders.contains(g)
                && p.role.is_none_or(|r| r.allowed().genders.contains(g))
                && p.race.is_none_or(|r| r.allowed().genders.contains(g))
        };
        p.gend.map_or_else(|| GENDERS.iter().any(ok), |g| ok(&g))
    }

    /// C's test does not look at the gender.
    // C: role.c ok_align
    pub fn ok_align(&self, p: Parts) -> bool {
        let ok = |a: &Alignment| {
            !self.aligns.contains(a)
                && p.role.is_none_or(|r| r.allowed().aligns.contains(a))
                && p.race.is_none_or(|r| r.allowed().aligns.contains(a))
        };
        p.align.map_or_else(|| ALIGNS.iter().any(ok), |a| ok(&a))
    }

    /// Whether `p` passes all four tests, an open part if it can be filled.
    pub fn ok(&self, p: Parts) -> bool {
        self.ok_role(p) && self.ok_race(p) && self.ok_gend(p) && self.ok_align(p)
    }

    /// Filters out what `word` names; false if it names nothing.
    // C: role.c setrolefilter
    pub fn setrolefilter(&mut self, word: &str) -> bool {
        fn add<T: PartialEq>(to: &mut Vec<T>, x: T) {
            if !to.contains(&x) {
                to.push(x);
            }
        }
        if let Some(r) = str2role(word).is() {
            add(&mut self.roles, r);
        } else if let Some(r) = str2race(word).is() {
            add(&mut self.races, r);
        } else if let Some(g) = str2gend(word).is() {
            add(&mut self.genders, g);
        } else if let Some(a) = str2align(word).is() {
            add(&mut self.aligns, a);
        } else {
            return false;
        }
        true
    }

    // C: role.c gotrolefilter
    pub fn gotrolefilter(&self) -> bool {
        *self != RoleFilter::default()
    }

    /// The filter as the options write it, part by part: "!Bar !Kni", "!human", "!male",
    /// "!chaotic".
    // C: role.c rolefilterstring
    pub fn rolefilterstring(&self) -> [String; 4] {
        fn list<'a>(words: impl Iterator<Item = &'a str>) -> String {
            let words: Vec<String> = words.map(|w| format!("!{w}")).collect();
            words.join(" ")
        }
        let roles = RoleId::ALL.into_iter().filter(|r| self.roles.contains(r));
        let races = RACE_IDS.into_iter().filter(|r| self.races.contains(r));
        let genders = GENDERS.into_iter().filter(|g| self.genders.contains(g));
        let aligns = ALIGNS.into_iter().filter(|a| self.aligns.contains(a));
        [
            list(roles.map(|r| &stats_of(r).name[..3])),
            list(races.map(|r| race_stats(r).noun)),
            list(genders.map(gender_adj)),
            list(aligns.map(align_adj)),
        ]
    }
}

impl CharacterPicks {
    /// The picks made.
    pub fn parts(&self) -> Parts {
        Parts {
            role: self.initrole.is(),
            race: self.initrace.is(),
            gend: self.initgend.is(),
            align: self.initalign.is(),
        }
    }
}

/// The first of `all` that `word` begins one of the names of. C's file codes ("Arc", "Hum",
/// "Mal", "Law") are beginnings of the names too.
fn named<T: Copy>(
    word: &str,
    all: &[T],
    names: impl Fn(T) -> [Option<&'static str>; 2],
) -> Pick<T> {
    if word.is_empty() {
        return Pick::None;
    }
    let begins = |name: &str| {
        let head = name.get(..word.len());
        head.is_some_and(|h| h.eq_ignore_ascii_case(word))
    };
    let found = all
        .iter()
        .find(|x| names(**x).into_iter().flatten().any(begins));
    match found {
        Some(x) => Pick::Is(*x),
        None if word == "*" || word == "@" || begins("random") => Pick::Random,
        None => Pick::None,
    }
}

// C: role.c str2role
pub fn str2role(word: &str) -> Pick<RoleId> {
    named(word, &RoleId::ALL, |r| {
        let role = stats_of(r);
        [Some(role.name), role.name_female]
    })
}

// C: role.c str2race
pub fn str2race(word: &str) -> Pick<RaceId> {
    named(word, &RACE_IDS, |r| {
        let race = race_stats(r);
        [Some(race.noun), Some(race.adjective)]
    })
}

// C: role.c str2gend
pub fn str2gend(word: &str) -> Pick<Gender> {
    named(word, &GENDERS, |g| [Some(gender_adj(g)), None])
}

// C: role.c str2align
pub fn str2align(word: &str) -> Pick<Alignment> {
    named(word, &ALIGNS, |a| [Some(align_adj(a)), None])
}
