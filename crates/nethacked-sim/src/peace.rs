//! Monster peacefulness in the sim: C `peace_minded` at creation
//! (`makemon.c:1299`), `setmangry` when the hero attacks (`mon.c:4265-4318`)
//! and the Elbereth `onscary` test (`monmove.c:240-302`).

use nethacked_arena::{ActorId, ActorRecord};
use nethacked_core::engraving::Engraving;
use nethacked_core::{adjalign, alignlim, calculate_malign, peace_minded, PeaceMindedInput};
use nethacked_data::ruleset::{MonsterDef, Ruleset};
use nethacked_data::{race_hostile, race_peaceful, MonsterSound, MonsterSpeciesId, RaceId};
use nethacked_types::{Alignment, Coord};
use rand::Rng;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// Whether C `Monnam` (`x_monnam`, `do_name.c`) puts "the" before this monster:
/// every non-unique monster (unique ones carry proper names).
pub(crate) fn monnam_article(ruleset: &Ruleset, name: &str) -> bool {
    !ruleset.monster(name).is_some_and(|a| a.is_unique)
}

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
        is_minion: arch.has_flag("minion"),
    }
}

/// C `peace_minded` with the C `rn2` draws taken from `rng`
/// (`rn2(n)` = `random_range(0..n)`).
pub(crate) fn roll_peace_minded(input: &PeaceMindedInput, rng: &mut impl Rng) -> bool {
    peace_minded(input, |n| rng.random_range(0..n))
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
        self.arena
            .items_carried_by(self.player_id)
            .into_iter()
            .any(|iid| {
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

    /// C `makemon` (`makemon.c:1299`): `mpeaceful = peace_minded(ptr)` for a
    /// newly created monster of `species`, drawing from the sim RNG only when C does.
    pub(crate) fn roll_spawn_peaceful(&mut self, species: MonsterSpeciesId) -> bool {
        let rs = std::sync::Arc::clone(&self.ruleset);
        let Some(def) = rs.monster_by_id(species) else {
            return false;
        };
        let input = peace_input(
            def,
            self.hero_alignment(),
            self.hero_race,
            self.alignment_record,
            self.hero_has_amulet(),
        );
        roll_peace_minded(&input, &mut self.rng)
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

    /// C `setmangry(mtmp, TRUE)` (`mon.c:4265-4318`), called after the hero's
    /// attack on a surviving monster (`wakeup(mon, TRUE)`, uhitm.c:1926, :5213).
    ///
    /// - Attacking from an Elbereth square a monster Elbereth scares (or a
    ///   peaceful one) is hypocritical: `adjalign(record > 5 ? -5 : -rnd(5))`
    ///   and the engraving is erased (mon.c:4267-4285).
    /// - A peaceful, non-tame target turns hostile; temple priest: `-5` if
    ///   co-aligned (`p_coaligned`, priest.c:370), else `+2`; anyone else `-1`
    ///   (mon.c:4296-4303), then "<Mon> gets angry!" (mon.c:4304-4306).
    /// - Attacking the hero's own quest leader angers the quest guardians
    ///   (`qst_guardians_respond`, mon.c:4312-4313, :4135-4159). C counts only
    ///   guardians the hero can see for the message; the sim counts all of them.
    ///
    /// Not modelled: `growl()` for non-humanoids (every peaceful the sim can make
    /// is humanoid), `peacefuls_respond` (mon.c:4315-4317), `u.ualign.abuse`.
    pub(crate) fn setmangry(&mut self, target_id: ActorId, events: &mut Vec<GameEvent>) {
        let Some(target) = self.arena.actors.get(target_id).cloned() else {
            return;
        };
        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return;
        };
        let lim = alignlim(self.scheduler.turn);
        let hero_square: Coord = player.coord;
        let engraving = self
            .level
            .get_engraving(hero_square)
            .filter(|e| e.text == "Elbereth")
            .cloned();
        if let Some(e) = engraving.as_ref() {
            if self.elbereth_scares(&target, Some(e)) || target.is_peaceful {
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::feel_hypocrite(self.locale).into(),
                });
                // mon.c:4280 `adjalign((u.ualign.record > 5) ? -5 : -rnd(5))`.
                let n = if self.alignment_record > 5 {
                    -5
                } else {
                    -(self.rnd(5) as i32)
                };
                self.alignment_record = adjalign(self.alignment_record, n, lim);
                if !player.intrinsics.blind {
                    events.push(GameEvent::LogMessage {
                        text: nethacked_i18n::Messages::engraving_fades(self.locale).into(),
                    });
                }
                self.level.remove_engraving(hero_square);
            }
        }

        if !target.is_peaceful || target.is_tame {
            return;
        }
        if let Some(t) = self.arena.actors.get_mut(target_id) {
            t.is_peaceful = false;
        }
        let delta = if is_temple_priest(&self.ruleset, &target) {
            // priest.c:370 p_coaligned: u.ualign.type == priest alignment.
            if target.alignment == player.alignment {
                -5
            } else {
                2
            }
        } else {
            -1
        };
        self.alignment_record = adjalign(self.alignment_record, delta, lim);
        events.push(GameEvent::LogMessage {
            text: nethacked_i18n::Messages::gets_angry(
                &target.name,
                monnam_article(&self.ruleset, &target.name),
                self.locale,
            ),
        });

        let quest_cfg = nethacked_core::get_role_quest_config_or_default(&self.role_name);
        if target.name.eq_ignore_ascii_case(quest_cfg.leader_name) {
            let mut got_mad = 0u32;
            for (_, mon) in self.arena.actors.iter_mut() {
                if !mon.is_dead
                    && mon.is_peaceful
                    && mon.name.eq_ignore_ascii_case(quest_cfg.guardian_name)
                {
                    mon.is_peaceful = false;
                    got_mad += 1;
                }
            }
            if got_mad > 0 {
                events.push(GameEvent::LogMessage {
                    text: nethacked_i18n::Messages::guardians_angry_too(
                        quest_cfg.guardian_name,
                        got_mad > 1,
                        self.locale,
                    ),
                });
            }
        }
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

    /// The species with C's `M2_MINION`, from the generated monster data.
    fn minions(w: &SimulationWorld) -> Vec<MonsterSpeciesId> {
        let defs = MonsterSpeciesId::all().filter_map(|id| w.ruleset.monster_by_id(id));
        defs.filter(|d| d.has_flag("minion"))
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
            assert!(w.roll_spawn_peaceful(MonsterSpeciesId::ERINYS));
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
            assert_eq!(w.roll_spawn_peaceful(MonsterSpeciesId::ANGEL), peaceful);
            assert_eq!(w.rng, before, "makemon draws nothing for a minion");
        }
    }
}
