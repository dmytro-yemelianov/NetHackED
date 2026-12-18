//! Monster peacefulness in the sim: C `peace_minded` at creation
//! (`makemon.c:1299`), `setmangry` when the hero attacks (`mon.c:4265-4318`)
//! and the Elbereth `onscary` test (`monmove.c:240-302`).

use nethacked_arena::ActorRecord;
use nethacked_core::engraving::Engraving;
use nethacked_core::{calculate_malign, peace_minded, PeaceMindedInput};
use nethacked_data::ruleset::{MonsterDef, Ruleset};
use nethacked_data::{race_hostile, race_peaceful, MonsterSound, MonsterSpeciesId, RaceId};
use nethacked_types::Alignment;

use crate::world::SimulationWorld;

/// C `u.ualign.type` as a number (`A_LAWFUL` 1, `A_NEUTRAL` 0, `A_CHAOTIC` -1).
pub(crate) fn alignment_type(a: Alignment) -> i32 {
    match a {
        Alignment::Lawful => 1,
        Alignment::Neutral => 0,
        Alignment::Chaotic | Alignment::Unaligned => -1,
    }
}

/// The `peace_minded` inputs for `arch` and the given hero state.
/// C: makemon.c peace_minded
pub(crate) fn peace_input(
    arch: &MonsterDef,
    hero_alignment: Alignment,
    hero_race: RaceId,
    hero_align_record: i32,
    hero_has_amulet: bool,
) -> PeaceMindedInput {
    PeaceMindedInput {
        always_peaceful: arch.peaceful_by_default,
        always_hostile: arch.always_hostile,
        leader_or_guardian: matches!(arch.msound, MonsterSound::Leader | MonsterSound::Guardian),
        nemesis: arch.msound == MonsterSound::Nemesis,
        is_erinys: arch.id == Some(MonsterSpeciesId::ERINYS),
        // not modelled: `u.ualign.abuse` is not tracked, so it reads 0 (unscheduled)
        hero_align_abuse: 0,
        race_peaceful: race_peaceful(hero_race, arch.m2_race),
        race_hostile: race_hostile(hero_race, arch.m2_race),
        monster_alignment: i32::from(arch.maligntyp),
        hero_alignment: alignment_type(hero_alignment),
        hero_align_record,
        hero_has_amulet,
        is_minion: nethacked_data::mondata::is_minion(arch),
    }
}

/// Whether the monster is a temple priest (C `ispriest`): the sim creates the
/// aligned cleric only as a temple priest (Minetown, Moloch's Sanctum).
pub(crate) fn is_temple_priest(ruleset: &Ruleset, mon: &ActorRecord) -> bool {
    ruleset
        .monster_for_actor(mon)
        .is_some_and(|a| a.id == Some(MonsterSpeciesId::ALIGNED_CLERIC))
}

/// C `isshk`: the sim's shopkeepers are the `shopkeeper` species.
pub(crate) fn is_shopkeeper(ruleset: &Ruleset, mon: &ActorRecord) -> bool {
    ruleset
        .monster_for_actor(mon)
        .is_some_and(|a| a.id == Some(MonsterSpeciesId::SHOPKEEPER))
}

impl SimulationWorld {
    /// C `u.uhave.amulet`: the hero carries the real Amulet of Yendor.
    pub(crate) fn hero_has_amulet(&self) -> bool {
        self.invent().into_iter().any(|iid| {
            self.arena
                .items
                .get(iid)
                .is_some_and(crate::actions::items::is_real_amulet)
        })
    }

    pub(crate) fn hero_alignment(&self) -> Alignment {
        self.arena
            .actors
            .get(self.player_id)
            .map(|p| p.alignment)
            .unwrap_or(Alignment::Neutral)
    }

    /// C `peace_minded(ptr)`: whether a new monster of `def` is peaceful to
    /// the hero. It draws only when C does.
    // C: makemon.c peace_minded
    pub(crate) fn peace_minded(&mut self, def: &MonsterDef) -> bool {
        let input = peace_input(
            def,
            self.hero_alignment(),
            self.hero_race,
            self.alignment_record,
            self.hero_has_amulet(),
        );
        peace_minded(&input, |n| self.rn2(n))
    }

    /// C `set_malign(mtmp)` (`makemon.c:2320-2366`): precalculate alignment adjustment upon monster death.
    pub(crate) fn set_monster_malign(&self, rec: &mut ActorRecord, def: &MonsterDef) {
        let quest_cfg = nethacked_core::get_role_quest_config_or_default(&self.role_name);
        let is_leader = matches!(def.msound, MonsterSound::Leader)
            || rec.name.eq_ignore_ascii_case(quest_cfg.leader_name);
        rec.malign = calculate_malign(
            def.maligntyp,
            self.hero_alignment(),
            rec.is_peaceful,
            is_leader,
            def.peaceful_by_default,
            def.always_hostile,
        );
    }

    /// C `onscary(x, y, mtmp)` (`monmove.c:240-302`) for the engraving under the
    /// hero: does a written Elbereth scare `mon`?
    ///
    /// `@`-class monsters (`mlet == S_HUMAN`, monmove.c:260) are taken from the
    /// archetype glyph. No BESTIARY entry is a minotaur, a Rider or a vault guard,
    /// so those exemptions are always false here (the core predicate keeps them).
    pub(crate) fn elbereth_scares(&self, mon: &ActorRecord, engraving: Option<&Engraving>) -> bool {
        let arch = self.ruleset.monster_for_actor(mon);
        let is_s_human = arch.is_some_and(|a| a.is_human);
        let exempt = nethacked_core::engraving::onscary_exempt(
            is_s_human,
            false,
            is_shopkeeper(&self.ruleset, mon),
            false,
        );
        nethacked_core::engraving::is_elbereth_ward_active(
            engraving,
            mon.intrinsics.blind,
            mon.is_unique,
            mon.is_peaceful,
            exempt,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A seed-7 world whose hero has `alignment` and alignment record `record`.
    fn world(alignment: Alignment, record: i32) -> SimulationWorld {
        let mut w = SimulationWorld::new_with_seed(7);
        w.arena.actors.get_mut(w.player_id).expect("hero").alignment = alignment;
        w.alignment_record = record;
        w
    }

    /// C `peace_minded(&mons[species])` for the hero of `w`, with every `rn2`
    /// bound recorded (each draw answers `n - 1`, the non-zero end).
    fn decide(w: &SimulationWorld, species: MonsterSpeciesId) -> (bool, Vec<u32>) {
        let def = w
            .ruleset
            .monster_by_id(species)
            .expect("species in ruleset");
        let input = peace_input(
            def,
            w.hero_alignment(),
            w.hero_race,
            w.alignment_record,
            false,
        );
        let mut draws = Vec::new();
        let peaceful = peace_minded(&input, |n| {
            draws.push(n);
            n - 1
        });
        (peaceful, draws)
    }

    /// [`SimulationWorld::peace_minded`] of `species`.
    fn roll(w: &mut SimulationWorld, species: MonsterSpeciesId) -> bool {
        let rules = std::sync::Arc::clone(&w.ruleset);
        w.peace_minded(rules.monster_by_id(species).expect("species"))
    }

    /// The species with C's `M2_MINION`, from the generated monster data.
    fn minions(w: &SimulationWorld) -> Vec<MonsterSpeciesId> {
        let defs = MonsterSpeciesId::all().filter_map(|id| w.ruleset.monster_by_id(id));
        defs.filter(|d| nethacked_data::mondata::is_minion(d))
            .filter_map(|d| d.id)
            .collect()
    }

    // C: makemon.c peace_minded (makemon.c:2280-2281)
    #[test]
    fn erinys_without_abuse_is_peaceful_without_a_draw() {
        for alignment in [Alignment::Lawful, Alignment::Neutral, Alignment::Chaotic] {
            let mut w = world(alignment, 0);
            assert_eq!(decide(&w, MonsterSpeciesId::ERINYS), (true, vec![]));
            let before = w.rng.clone();
            assert!(roll(&mut w, MonsterSpeciesId::ERINYS));
            assert_eq!(w.rng, before, "makemon draws nothing for an erinys");
        }
    }

    // C: makemon.c peace_minded (makemon.c:2298-2299)
    #[test]
    fn coaligned_minion_follows_the_record_without_a_draw() {
        let w = world(Alignment::Lawful, 0);
        assert!(minions(&w).contains(&MonsterSpeciesId::ANGEL));
        let def = w
            .ruleset
            .monster_by_id(MonsterSpeciesId::ANGEL)
            .expect("Angel");
        assert!(def.maligntyp > 0 && def.m2_race.is_none() && !def.always_hostile);
        for (record, peaceful) in [(0, true), (10, true), (-1, false), (-20, false)] {
            let mut w = world(Alignment::Lawful, record);
            assert_eq!(decide(&w, MonsterSpeciesId::ANGEL), (peaceful, vec![]));
            let before = w.rng.clone();
            assert_eq!(roll(&mut w, MonsterSpeciesId::ANGEL), peaceful);
            assert_eq!(w.rng, before, "makemon draws nothing for a minion");
        }
    }
}
