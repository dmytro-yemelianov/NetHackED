//! What its class and species bring a monster at birth, in C's order
//! (makemon.c:1299-1429): its attitude, its disguise or its sleep, its shape
//! and name, and the changes of heart.

use std::sync::Arc;

use nethacked_arena::ActorId;
use nethacked_core::peace::A_NONE;
use nethacked_data::monster_tables::GHOSTNAMES;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{mondata, ItemKindId as K, MonsterSound, MonsterSpeciesId as M, Prop, RaceId};

use super::Birth;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::peace::alignment_type;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// Whether it is peaceful, then the case of its class: a mimic's
    /// disguise, a hiding place, a sleeper, an old grudge (makemon.c:1299-1347).
    // not modelled: `new_light_source` of a glowing one (sight asks `emits_light`; light sources are M6's)
    // C: makemon.c makemon
    pub(super) fn settle_in(
        &mut self,
        birth: &Birth,
        def: &MonsterDef,
        events: &mut Vec<GameEvent>,
    ) {
        let mon = birth.mon;
        let angry = birth.mmflags.contains(MmFlags::ANGRY);
        self.arena.actors[mon].is_peaceful = !angry && self.peace_minded(def);
        if birth.mmflags.contains(MmFlags::MINVIS) {
            self.mon_set_minvis(mon, false);
        }
        match def.glyph {
            'm' => self.set_mimic_sym(mon),
            's' | 'S' if self.in_mklev => {
                let at = self.arena.actors[mon].coord;
                self.mkobj_at(None, at, true);
                self.hideunder(mon, events);
            }
            ';' if self.in_mklev => {
                self.hideunder(mon, events);
            }
            'y' | 'E' if matches!(def.id, Some(M::STALKER | M::BLACK_LIGHT)) => {
                let m = &mut self.arena.actors[mon].mon;
                (m.perminvis, m.minvis) = (true, true);
            }
            'l' => self.arena.actors[mon].mon.msleeping = true,
            'J' | 'n' => {
                if self.rn2(5) != 0 && !self.hero_has_amulet() {
                    self.arena.actors[mon].mon.msleeping = true;
                }
            }
            'o' if self.hero_race == RaceId::Elf => {
                self.arena.actors[mon].is_peaceful = false;
            }
            'u' if mondata::is_unicorn(def) => {
                let hero = alignment_type(self.hero_alignment());
                if i32::from(def.maligntyp).signum() == hero.signum() {
                    self.arena.actors[mon].is_peaceful = true;
                }
            }
            'B' if self.inhell() && mondata::is_bat(def) => {
                self.mon_adjust_speed(mon, 2, None, events);
            }
            _ => {}
        }
    }

    /// A shapeshifter takes a shape; a ghost gets a name; some have an object
    /// of their own (makemon.c:1348-1389). One that changed has no pack.
    // C: makemon.c makemon
    pub(super) fn shape_and_name(
        &mut self,
        birth: &mut Birth,
        def: &MonsterDef,
        events: &mut Vec<GameEvent>,
    ) {
        let mon = birth.mon;
        let vlad = def.id == Some(M::VLAD_THE_IMPALER);
        let mut mitem = vlad.then_some(K::CANDELABRUM_OF_INVOCATION);
        let cham = if self.h_or_e(Prop::ProtFromShapeChangers) {
            None
        } else {
            self.pm_to_cham(birth.mndx)
        };
        if let Some(cham) = cham {
            let own = self.ruleset.monsters[cham].actor_species();
            self.arena.actors[mon].mon.cham = Some(own);
            // Vlad stays in his normal shape so he can carry the Candelabrum
            // not modelled: a shapeshifter made in the monsters' turn
            // (msummon, M5c), which sees svc.context.mon_moving
            if !vlad && self.newcham(mon, None, 0, false, events) {
                birth.allow_minvent = false;
            }
        } else if def.id == Some(M::WIZARD_OF_YENDOR) {
            self.arena.actors[mon].mon.iswiz = true;
            self.attack.no_of_wizards += 1; // makemon.c:1371
            let earth = self.current_branch == nethacked_types::BranchId::AstralPlane;
            // C Is_earthlevel: the endgame's level 5 (dungeon.lua "earth")
            if self.attack.no_of_wizards == 1 && earth && self.depth == 5 {
                mitem = Some(K::SPE_DIG);
            }
        } else if def.id == Some(M::GHOST) && !birth.mmflags.contains(MmFlags::NONAME) {
            let name = self.rndghostname();
            self.christen_monst(mon, &name);
        } else if def.id == Some(M::CROESUS) {
            mitem = Some(K::TWO_HANDED_SWORD);
        } else if def.msound == MonsterSound::Nemesis {
            mitem = Some(K::BELL_OF_OPENING);
        } else if def.id == Some(M::PESTILENCE) {
            mitem = Some(K::POT_SICKNESS);
        }
        if let Some(otyp) = mitem.filter(|_| birth.allow_minvent) {
            self.mongets(mon, otyp, events);
        }
    }

    /// C `rndghostname()`: one of the ghosts' names, or one time in seven the
    /// hero's own.
    // C: do_name.c rndghostname
    pub fn rndghostname(&mut self) -> String {
        if self.rn2(7) != 0 {
            GHOSTNAMES[self.rn2(GHOSTNAMES.len() as u32) as usize].to_owned()
        } else {
            self.arena.actors[self.player_id].name.clone()
        }
    }

    /// In a new level four in five of some kinds sleep; one made next to the
    /// hero takes her for being where she seems to be (makemon.c:1391-1402).
    // C: makemon.c makemon
    pub(super) fn sleep_or_notice(&mut self, birth: &Birth, def: &MonsterDef) {
        if !self.in_mklev {
            if birth.byyou {
                self.set_apparxy(birth.mon);
            }
            return;
        }
        let sleeper = matches!(def.id, Some(M::WUMPUS | M::LONG_WORM | M::GIANT_EEL));
        if (mondata::is_ndemon(def) || sleeper) && !self.hero_has_amulet() && self.rn2(5) != 0 {
            self.arena.actors[birth.mon].mon.msleeping = true;
        }
    }

    /// The last changes of its attitude, and what killing it means for the
    /// hero (makemon.c:1403-1429): a prince to be bribed, a raven and its
    /// beak, a cleric or an Angel who is some god's minion.
    // C: makemon.c makemon
    pub(super) fn change_of_heart(&mut self, birth: &Birth, def: &MonsterDef) {
        let mon = birth.mon;
        let (epri, emin) = (
            birth.mmflags.contains(MmFlags::EPRI),
            birth.mmflags.contains(MmFlags::EMIN),
        );
        if mondata::is_dprince(def) && def.msound == MonsterSound::Bribe {
            let wary = self.u_wield_art("ART_EXCALIBUR") || self.u_wield_art("ART_DEMONBANE");
            let m = &mut self.arena.actors[mon];
            (m.mon.minvis, m.mon.perminvis, m.mon.mavenge) = (true, true, false);
            m.is_peaceful = !wary;
        }
        let beak = self.otyp(self.uwep()) == Some(K::BEC_DE_CORBIN);
        if def.id == Some(M::RAVEN) && beak {
            self.arena.actors[mon].is_peaceful = true;
        }
        let allowtail = !birth.mmflags.contains(MmFlags::NOTAIL);
        if def.id == Some(M::LONG_WORM) && self.new_worm_tail(mon, allowtail) {
            let at = self.arena.actors[mon].coord;
            (self.count_wsegs(mon) != 0).then(|| self.place_worm_tail_randomly(mon, at));
        }
        let minion = match def.id {
            Some(M::ALIGNED_CLERIC | M::HIGH_CLERIC) => !epri && !emin,
            Some(M::ANGEL) => !emin && self.rn2(3) == 0,
            _ => false,
        };
        if minion {
            self.random_minion(birth);
        }
        self.set_malign(mon); // having finished peaceful changes
    }

    /// The minion of a random god, true to it or a renegade (makemon.c:
    /// 1417-1427). Peaceful to a hero of the same god unless a renegade.
    // C: makemon.c makemon
    fn random_minion(&mut self, birth: &Birth) {
        self.newemin(birth.mon);
        let min_align = self.rn2(3) as i8 - 1; // no A_NONE
        let renegade = birth.mmflags.contains(MmFlags::ANGRY) || self.rn2(3) == 0;
        let coaligned = i32::from(min_align) == alignment_type(self.hero_alignment());
        let m = &mut self.arena.actors[birth.mon];
        m.mon.isminion = true; // make priest be a roamer
        if let Some(e) = m.mon.emin.as_mut() {
            (e.min_align, e.renegade) = (min_align, renegade);
        }
        m.is_peaceful = coaligned != renegade;
    }

    /// C `newemin(mtmp)`: a minion's record, of the god of alignment 0 and
    /// no renegade until its maker says, which keeps the monster's own
    /// number (`parentmid`).
    // not modelled: mextra, whose emin is MonState.emin here
    // C: minion.c newemin
    pub(crate) fn newemin(&mut self, mon: ActorId) {
        let m = &mut self.arena.actors[mon].mon;
        if m.emin.is_none() {
            let parentmid = m.m_id;
            m.emin = Some(nethacked_arena::Emin {
                parentmid,
                ..Default::default()
            });
        }
    }

    /// C `set_malign(mon)`: what killing it is worth to the hero's alignment;
    /// a minion's god's alignment counts, not its species'.
    // not modelled: the shrine of a priest (EPRI shralign), which the
    // callers pass to set_malign_as (M5c)
    // C: makemon.c set_malign
    pub(crate) fn set_malign(&mut self, mon: ActorId) {
        let m = &self.arena.actors[mon].mon;
        let own = m.emin.as_ref().filter(|_| m.isminion).map(|e| e.min_align);
        self.set_malign_as(mon, own);
    }

    /// [`Self::set_malign`] of a priest or a minion of the god `own`.
    // C: makemon.c set_malign
    pub(crate) fn set_malign_as(&mut self, mon: ActorId, own: Option<i8>) {
        let rules = Arc::clone(&self.ruleset);
        let Some(def) = rules.monster_for_actor(&self.arena.actors[mon]) else {
            return;
        };
        let mal = match own {
            Some(A_NONE) => A_NONE,
            Some(god) => god * 5,
            None => def.maligntyp,
        };
        let peaceful = self.arena.actors[mon].is_peaceful;
        self.arena.actors[mon].malign = nethacked_core::calculate_malign(
            mal,
            self.hero_alignment(),
            peaceful,
            def.msound == MonsterSound::Leader,
            // the fields of the species, which a pack can set, as peace_minded
            def.peaceful_by_default,
            def.always_hostile,
        );
    }

    /// C `u_wield_art(art)`: the hero wields this artifact.
    // C: artifact.c is_art
    pub(crate) fn u_wield_art(&self, art: &str) -> bool {
        let uwep = self.uwep().and_then(|id| self.arena.items.get(id));
        uwep.is_some_and(|it| it.artifact_id.as_deref() == Some(art))
    }
}
