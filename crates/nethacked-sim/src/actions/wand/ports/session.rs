//! The [`Session`] of a zap: its level and what the hero sees as it starts.
use nethacked_arena::{ActorId, ActorRecord};
use nethacked_data::ruleset::Ruleset;
use nethacked_i18n::monnam::{Holy, MonsterView};
use nethacked_types::{BranchId, Locale};

pub struct Session<'a> {
    pub ruleset: &'a Ruleset,
    pub locale: Locale,
    pub branch: BranchId,
    pub depth: usize,
    pub level_difficulty: i32,       // C `level_difficulty()` of the level
    pub hero_blind: bool,            // C `Blind` as the command starts
    pub unspotted: &'a [ActorId],    // C `!canspotmon(mtmp)` as it starts
    pub holy: &'a [(ActorId, Holy)], // the priests and minions, for their names
}

/// The [`Session`] of a zap: its level, and what the hero sees as it starts.
pub(crate) fn zap_session<'a>(
    ruleset: &'a Ruleset,
    locale: Locale,
    (branch, depth, level_difficulty): (BranchId, usize, i32),
    (hero_blind, unspotted, holy): (bool, &'a [ActorId], &'a [(ActorId, Holy)]),
) -> Session<'a> {
    Session {
        ruleset,
        locale,
        branch,
        depth,
        level_difficulty,
        hero_blind,
        unspotted,
        holy,
    }
}

impl Session<'_> {
    /// What the hero's messages name the monster `id` by.
    // not modelled: Hallucination, which the wand's session does not carry (M8)
    // C: part of `x_monnam` (do_name.c)
    pub(in crate::actions::wand) fn view(&self, id: ActorId, mon: &ActorRecord) -> MonsterView {
        let spotted = !self.unspotted.contains(&id);
        let mut view = crate::monnam::view_of(self.ruleset, mon, spotted, !self.hero_blind);
        view.holy = self.holy.iter().find(|h| h.0 == id).map(|h| h.1.clone());
        view
    }
}
