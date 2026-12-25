//! The four picks of a character before there is one: C `flags.initrole`, `initrace`,
//! `initgend`, `initalign` (flag.h) and the role filter (`svm`'s `struct role_filter`).
//! Role, race, gender and alignment are each a choice of its own, within C's `allow` sets.

use nethacked_types::Alignment;
use serde::{Deserialize, Serialize};

use crate::roles::{Allowed, Gender, RaceId, RoleId};

/// C `ROLE_NONE`, `ROLE_RANDOM` or a pick.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pick<T> {
    #[default]
    None,
    Random,
    Is(T),
}

/// What the player has filtered out: C `filter.roles[]` and the race, gender and alignment
/// bits of `filter.mask`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleFilter {
    pub roles: Vec<RoleId>,
    pub races: Vec<RaceId>,
    pub genders: Vec<Gender>,
    pub aligns: Vec<Alignment>,
}

/// C `flags.initrole`, `initrace`, `initgend`, `initalign` and the filter.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterPicks {
    pub initrole: Pick<RoleId>,
    pub initrace: Pick<RaceId>,
    pub initgend: Pick<Gender>,
    pub initalign: Pick<Alignment>,
    pub filter: RoleFilter,
}

impl Allowed {
    /// Whether the two `allow` sets share a race, a gender and an alignment (C's test of a
    /// role against a race: each of the three masks of `allow`).
    pub fn overlaps(&self, other: &Allowed) -> bool {
        self.races.iter().any(|r| other.races.contains(r))
            && self.genders.iter().any(|g| other.genders.contains(g))
            && self.aligns.iter().any(|a| other.aligns.contains(a))
    }
}
