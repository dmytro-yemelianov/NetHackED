//! Summoning: a demon's or a minion's kin (C minion.c `msummon`, mhitu.c
//! `summonmu`) and a god's minion (`summon_minion`).

use nethacked_arena::ActorId;
use nethacked_data::attack_tables::ELEMENTALS;
use nethacked_data::mondata::{
    is_demon, is_dlord, is_dprince, is_human, is_lord, is_ndemon, is_were, unique_corpstat,
};
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::grammar::makeplural;
use nethacked_i18n::monnam::{a_monnam_cap, monnam_cap};
use nethacked_i18n::{Environ, Messages};
use nethacked_types::Alignment;

use super::{sgn, A_CHAOTIC, A_LAWFUL, A_NEUTRAL, A_NONE};
use crate::events::GameEvent;
use crate::makemon::STRAT_APPEARMSG;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::peace::alignment_type;
use crate::pets::growl_sound;
use crate::world::{say, SimulationWorld};

/// C `msummon_environ(mptr, &cloud)`: what a summoned monster appears in.
// C: mondata.c msummon_environ
pub(crate) fn msummon_environ(mptr: &MonsterDef) -> Environ {
    let id = match mptr.glyph {
        'A' => Some(M::ANGEL),
        'y' => Some(M::YELLOW_LIGHT),
        _ => mptr.id,
    };
    match id {
        Some(
            M::WATER_DEMON
            | M::AIR_ELEMENTAL
            | M::WATER_ELEMENTAL
            | M::FOG_CLOUD
            | M::ICE_VORTEX
            | M::FREEZING_SPHERE,
        ) => Environ::Vapor,
        Some(M::STEAM_VORTEX) => Environ::Steam,
        Some(M::ENERGY_VORTEX | M::SHOCKING_SPHERE) => Environ::Sparks,
        Some(M::EARTH_ELEMENTAL | M::DUST_VORTEX) => Environ::Dust,
        Some(M::FIRE_ELEMENTAL | M::FIRE_VORTEX | M::FLAMING_SPHERE) => Environ::Flame,
        Some(M::ANGEL | M::YELLOW_LIGHT) => Environ::Light,
        _ => Environ::Smoke,
    }
}

impl SimulationWorld {
    /// C `ROLL_FROM(elementals)`.
    fn roll_elemental(&mut self) -> Option<Mndx> {
        let i = self.rn2(ELEMENTALS.len() as u32) as usize;
        self.species_index(ELEMENTALS[i])
    }

    /// C `msummon(mon)`: `mon` (`None`: the Wizard, who has no body here)
    /// calls its kin to the hero. The number of monsters that came.
    // C: minion.c msummon
    pub fn msummon(&mut self, mon: Option<ActorId>, events: &mut Vec<GameEvent>) -> i32 {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let wizard = self.species_index(M::WIZARD_OF_YENDOR);
        let (ptr, atyp) = match mon {
            Some(mon) => {
                let Some(ptr) = rules.monster_for_actor(&self.arena.actors[mon]) else {
                    return 0;
                };
                if self.u_wield_art("ART_DEMONBANE") && is_demon(ptr) {
                    if self.canseemon(&self.arena.actors[mon]) {
                        let who = monnam_cap(&self.monster_view(mon), self.locale);
                        say(events, &Messages::looks_puzzled(&who, self.locale));
                    }
                    return 0;
                }
                (ptr, self.mon_aligntyp(&self.arena.actors[mon]))
            }
            None => {
                let Some(ptr) = wizard.map(|w| &rules.monsters[w]) else {
                    return 0;
                };
                (ptr, align_sign(ptr.maligntyp))
            }
        };
        let Some((mut dtype, mut cnt)) = self.msummon_pick(mon, ptr, atyp) else {
            return 0;
        };
        // sanity checks
        if cnt > 1 && unique_corpstat(&rules.monsters[dtype]) {
            cnt = 1;
        }
        // a unique being re-summoned (the only way an extinct dtype gets this
        // far): try another
        if self.is_gone(dtype) {
            match self.ndemon(atyp) {
                Some(d) => dtype = d,
                None => return 0,
            }
        }
        self.msummon_make(dtype, cnt, atyp, events)
    }

    /// The species `msummon` picks and how many (minion.c:85-127).
    fn msummon_pick(
        &mut self,
        mon: Option<ActorId>,
        ptr: &MonsterDef,
        atyp: i8,
    ) -> Option<(Mndx, i32)> {
        let own = ptr.id.and_then(|i| self.species_index(i));
        let twice_ndemon = |w: &mut Self, d: Option<Mndx>| -> Option<(Mndx, i32)> {
            let d = d?;
            let two = w.rn2(4) == 0 && is_ndemon(&w.ruleset.monsters[d]);
            Some((d, if two { 2 } else { 1 }))
        };
        if is_dprince(ptr) || ptr.id == Some(M::WIZARD_OF_YENDOR) {
            let d = if self.rn2(20) == 0 {
                self.dprince(atyp)
            } else if self.rn2(4) == 0 {
                self.dlord(atyp)
            } else {
                self.ndemon(atyp)
            };
            twice_ndemon(self, d)
        } else if is_dlord(ptr) {
            let d = if self.rn2(50) == 0 {
                self.dprince(atyp)
            } else if self.rn2(20) == 0 {
                self.dlord(atyp)
            } else {
                self.ndemon(atyp)
            };
            twice_ndemon(self, d)
        } else if ptr.id == Some(M::BONE_DEVIL) {
            Some((self.species_index(M::SKELETON)?, 1))
        } else if is_ndemon(ptr) {
            let d = if self.rn2(20) == 0 {
                self.dlord(atyp)
            } else if self.rn2(6) == 0 {
                self.ndemon(atyp)
            } else {
                own
            };
            Some((d?, 1))
        } else {
            self.msummon_pick_minion(mon, ptr, atyp, own)
        }
    }

    /// `msummon`'s pick for a lawful minion or an Angel (minion.c:102-127).
    fn msummon_pick_minion(
        &mut self,
        mon: Option<ActorId>,
        ptr: &MonsterDef,
        atyp: i8,
        own: Option<Mndx>,
    ) -> Option<(Mndx, i32)> {
        let twice_minion = |w: &mut Self, d: Option<Mndx>| -> Option<(Mndx, i32)> {
            let d = d?;
            let two = w.rn2(4) == 0 && !is_lord(&w.ruleset.monsters[d]);
            Some((d, if two { 2 } else { 1 }))
        };
        if mon.is_some_and(|m| self.is_lminion(m)) {
            let lord = is_lord(ptr);
            let d = if lord && self.rn2(20) == 0 {
                self.llord()
            } else if lord || self.rn2(6) == 0 {
                self.lminion()
            } else {
                own
            };
            twice_minion(self, d)
        } else if ptr.id == Some(M::ANGEL) {
            // non-lawful angels can also summon
            let d = if self.rn2(6) == 0 {
                match atyp {
                    A_NEUTRAL => self.roll_elemental(),
                    A_CHAOTIC | A_NONE => self.ndemon(atyp),
                    _ => None, // see summon_minion
                }
            } else {
                self.species_index(M::ANGEL)
            };
            twice_minion(self, d)
        } else {
            None
        }
    }

    /// `msummon`'s `cnt` monsters of `dtype` at the hero (minion.c:145-192):
    /// the census difference.
    // C: part of `msummon` (minion.c)
    fn msummon_make(
        &mut self,
        dtype: Mndx,
        mut cnt: i32,
        atyp: i8,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        // some candidates can generate a group of monsters, so simple count
        // of non-null makemon() result is not sufficient
        let census = self.monster_census(false);
        let mut result = 0;
        let mut xlight = false;
        let angel = self.species_index(M::ANGEL);
        while cnt > 0 {
            let at = Some(self.hero_coord());
            if let Some(mtmp) =
                self.makemon(Some(dtype), at, MmFlags::EMIN | MmFlags::NOMSG, events)
            {
                result += 1;
                // an angel's alignment should match the summoner
                if Some(dtype) == angel {
                    self.make_minion(mtmp, atyp, None);
                }
                if self.mdat(mtmp).is_some_and(|d| d.glyph == 'A') && !self.blind() {
                    let at = self.arena.actors[mtmp].coord;
                    self.show_transient_light(None, at, events);
                    xlight = true;
                }
                if cnt == 1 && self.canseemon(&self.arena.actors[mtmp]) {
                    let env = self.mdat(mtmp).map_or(Environ::Smoke, msummon_environ);
                    let who = a_monnam_cap(&self.monster_view(mtmp), self.locale);
                    say(events, &Messages::appears_in_a(&who, env, self.locale));
                }
            }
            cnt -= 1;
        }
        if xlight {
            self.transient_light_cleanup(events);
        }
        // how many monsters exist now compared to before?
        if result != 0 {
            result = self.monster_census(false) - census;
        }
        result
    }

    /// A minion of the god `atyp`: renegade as given, or (`None`) when it is
    /// of the hero's god but not peaceful or peaceful but of another.
    fn make_minion(&mut self, mon: ActorId, atyp: i8, renegade: Option<bool>) {
        let us = alignment_type(self.hero_alignment());
        let m = &mut self.arena.actors[mon];
        let renegade = renegade.unwrap_or((i32::from(atyp) != us) ^ !m.is_peaceful);
        m.mon.isminion = true;
        if let Some(e) = m.mon.emin.as_mut() {
            (e.min_align, e.renegade) = (atyp, renegade);
        }
    }

    /// C `summon_minion(alignment, talk)`: the god of `alignment` sends a
    /// hostile minion at the hero, with its voice when `talk`. The engine
    /// has no unaligned hero (C's `impossible`).
    // C: minion.c summon_minion
    pub fn summon_minion(&mut self, alignment: i8, talk: bool, events: &mut Vec<GameEvent>) {
        let mnum = match alignment {
            A_LAWFUL => self.lminion(),
            A_NEUTRAL => self.roll_elemental(),
            _ => self.ndemon(alignment), // chaotic or A_NONE
        };
        if let Some(mnum) = mnum {
            self.summon_minion_of(mnum, alignment, talk, events);
        }
    }

    /// `summon_minion`'s monster of `mnum`: a minion unless it is a
    /// shopkeeper, a guard or a cleric (minion.c:218-256).
    // C: minion.c summon_minion
    fn summon_minion_of(
        &mut self,
        mnum: Mndx,
        alignment: i8,
        talk: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let id = self.ruleset.monsters[mnum].id;
        let priestly = [M::SHOPKEEPER, M::GUARD, M::ALIGNED_CLERIC, M::HIGH_CLERIC];
        let minion = !id.is_some_and(|i| priestly.contains(&i));
        let flags = if minion {
            MmFlags::EMIN | MmFlags::NOMSG
        } else {
            MmFlags::NOMSG
        };
        let Some(mon) = self.makemon(Some(mnum), Some(self.hero_coord()), flags, events) else {
            return;
        };
        if minion {
            self.make_minion(mon, alignment, Some(false));
        }
        if talk {
            let god = self.align_gname(Some(god_of(alignment)));
            say(
                events,
                &Messages::voice_booms(&god, self.deaf(), self.locale),
            );
            say(events, Messages::thine_indiscretion(self.locale));
            if self.canspotmon(&self.arena.actors[mon]) {
                let who = a_monnam_cap(&self.monster_view(mon), self.locale);
                say(events, &Messages::appears_before_you(&who, self.locale));
            }
            self.arena.actors[mon].mon.mstrategy &= !STRAT_APPEARMSG;
        }
        // don't call set_malign(); player was naughty
        self.arena.actors[mon].is_peaceful = false;
    }

    /// C `summonmu(mtmp, youseeit)`: a demon may call its kin, a were may
    /// change its form and call its kind (mattacku, mhitu.c:956).
    // C: mhitu.c summonmu
    pub fn summonmu(&mut self, mon: ActorId, youseeit: bool, events: &mut Vec<GameEvent>) {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let Some(mdat) = rules.monster_for_actor(&self.arena.actors[mon]) else {
            return;
        };
        if is_demon(mdat) {
            let amorous = matches!(mdat.id, Some(M::BALROG | M::AMOROUS_DEMON));
            let chance = if self.inhell() { 10 } else { 16 };
            if !amorous && self.rn2(chance) == 0 {
                self.msummon(Some(mon), events);
            }
            return; // no such thing as a demon were creature, so we're done
        }
        if !is_were(mdat) {
            return;
        }
        // Protection_from_shape_changers stops new_were one way only; C says
        // so here for clarity
        let prot = self.protection_from_shape_changers();
        if is_human(mdat) {
            // maybe switch to animal form
            if !prot && self.rn2(5 - u32::from(self.night()) * 2) == 0 {
                self.new_were(mon, events);
            }
        } else if prot || self.rn2(30) == 0 {
            // maybe switch back to human form
            self.new_were(mon, events);
        }
        // the form change invalidates the cached data; not blocked by
        // Protection_from_shape_changers
        if self.rn2(10) == 0 {
            self.were_help(mon, youseeit, events);
        }
    }

    /// `summonmu`'s call for help (mhitu.c:989-1023).
    fn were_help(&mut self, mon: ActorId, youseeit: bool, events: &mut Vec<GameEvent>) {
        if youseeit {
            let who = monnam_cap(&self.monster_view(mon), self.locale);
            say(events, &Messages::summons_help(&who, self.locale));
        }
        let Some(mdat) = self.monsndx(mon) else {
            return;
        };
        let (numhelp, numseen, kind) = self.were_summon(mdat, false, events);
        let kind = if kind.is_empty() {
            "creature".to_string()
        } else {
            kind
        };
        if youseeit {
            if numhelp > 0 && numseen == 0 {
                say(events, Messages::hemmed_in(self.locale));
            } else if numhelp <= 0 {
                say(events, Messages::none_comes(self.locale));
            }
            return;
        }
        let deaf = self.deaf();
        if let Some(d) = self.mdat(mon).filter(|_| !deaf) {
            let growls = makeplural(growl_sound(d.msound));
            say(events, &Messages::something_growls(&growls, self.locale));
        }
        if numhelp > 0 {
            if numseen < 1 {
                say(events, Messages::hemmed_in(self.locale));
            } else {
                say(
                    events,
                    &Messages::helpers_appear(&kind, numseen, deaf, self.locale),
                );
            }
        } // else no help came; but you didn't know it tried
    }
}

/// C `(maligntyp == A_NONE) ? A_NONE : sgn(maligntyp)`.
fn align_sign(maligntyp: i8) -> i8 {
    if maligntyp == A_NONE {
        A_NONE
    } else {
        sgn(maligntyp)
    }
}

/// The god of the alignment `a` for `align_gname`: Moloch for `A_NONE`.
pub(crate) fn god_of(a: i8) -> Alignment {
    match a {
        A_LAWFUL => Alignment::Lawful,
        A_NEUTRAL => Alignment::Neutral,
        A_CHAOTIC => Alignment::Chaotic,
        _ => Alignment::Unaligned,
    }
}

#[cfg(test)]
mod tests {
    use nethacked_data::MonsterSpeciesId as M;

    use crate::world::SimulationWorld;

    /// C minion.c:229-238: a shopkeeper, a guard or a cleric is made with
    /// no `MM_EMIN`: no minion of the god (no pick of `summon_minion` gives
    /// one, so the species is forced here). A cleric is still makemon's
    /// roaming minion of a random god (makemon.c:1414-1427).
    #[test]
    fn a_shopkeeper_is_not_made_a_minion() {
        let kinds = [
            (M::SHOPKEEPER, false),
            (M::GUARD, false),
            (M::HIGH_CLERIC, true),
            (M::JACKAL, true),
        ];
        for (species, minion) in kinds {
            let mut w = SimulationWorld::new_with_seed(5);
            let mnum = w.species_index(species).expect("a species");
            let before = w.fmon();
            let mut events = Vec::new();
            w.summon_minion_of(mnum, 1, false, &mut events);
            let made: Vec<_> = w
                .fmon()
                .into_iter()
                .filter(|m| !before.contains(m))
                .collect();
            let m = &w.arena.actors[made[0]];
            assert_eq!(
                (m.mon.isminion, m.mon.emin.is_some()),
                (minion, minion),
                "{species:?}"
            );
            if species == M::JACKAL {
                let e = m.mon.emin.as_ref().unwrap();
                assert_eq!((e.min_align, e.renegade), (1, false));
            }
            assert!(!m.is_peaceful, "{species:?}");
        }
    }
}
