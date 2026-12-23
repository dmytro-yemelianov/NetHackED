//! The Wizard comes back, and the trouble for the one who did him in (C
//! wizard.c `resurrect`, `intervene`, `wizdeadorgone`).

use nethacked_arena::{ActorId, ItemLocation};
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::Messages;
use nethacked_types::{BranchId, LARGEST_INT};

use crate::events::GameEvent;
use crate::makemon::STRAT_WAITMASK;
use crate::mon_types::{MigratingMon, MmFlags};
use crate::mtravel::Arrival;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `resurrect()`: a new Wizard when none is left, else one that waits
    /// on `migrating_mons` without the Amulet comes back to the hero; then
    /// the voice.
    // not modelled: the call when the hero leaves a level (do.c:1889, `goto_level` into the endgame, M6c)
    // C: wizard.c resurrect
    pub fn resurrect(&mut self, events: &mut Vec<GameEvent>) {
        let (verb, mtmp) = if self.attack.no_of_wizards == 0 {
            // make a new Wizard
            let wiz = self.species_index(M::WIZARD_OF_YENDOR);
            let at = self.hero_coord();
            let mtmp = self.makemon(wiz, Some(at), MmFlags::NOWAIT, events);
            // affects experience; he's not coming back from a corpse
            // but is subject to repeated killing like a revived corpse
            if let Some(m) = mtmp {
                self.arena.actors[m].mon.mrevived = true;
            }
            ("kill", mtmp)
        } else {
            // look for a migrating Wizard
            ("elude", self.migrating_wizard(events))
        };
        let Some(mtmp) = mtmp else {
            return;
        };
        let m = &mut self.arena.actors[mtmp];
        m.mon.mstrategy &= !STRAT_WAITMASK;
        (m.is_tame, m.tameness, m.is_peaceful) = (false, 0, false); // paranoia
        self.set_malign(mtmp);
        if !self.deaf() {
            say(events, Messages::a_voice_booms_out(self.locale));
            say(events, &Messages::thou_couldst(verb == "kill", self.locale));
        }
    }

    /// C `resurrect`, the walk of `migrating_mons` (newest first): a Wizard
    /// with no Amulet who has been away catches up; one not helpless leaves
    /// the list and arrives, `None` when he went to limbo. A second Wizard
    /// waits until the next resurrection.
    // C: wizard.c resurrect
    fn migrating_wizard(&mut self, events: &mut Vec<GameEvent>) -> Option<ActorId> {
        let moves = self.scheduler.turn as i64;
        let mut i = 0;
        while i < self.migrating.len() {
            let mm = &self.migrating[i];
            let elapsed = moves - mm.actor.mon.mlstmv;
            // if he has the Amulet, he won't bring it to you
            if !(mm.actor.mon.iswiz && !migrant_has_amulet(mm) && elapsed > 0) {
                i += 1;
                continue;
            }
            let mm = self.migrating.remove(i);
            let (mux, muy, mtrack2, mtrack1, mtrack0) =
                (mm.mux, mm.muy, mm.mtrack2, mm.mtrack1, mm.mtrack0);
            let mon = self.put_back(mm);
            self.mon_catchup_elapsed_time(mon, elapsed);
            let elapsed = elapsed.min(i64::from(LARGEST_INT) - 1) / 50;
            if self.arena.actors[mon].mon.msleeping && self.rn2(elapsed as u32 + 1) != 0 {
                self.arena.actors[mon].mon.msleeping = false;
            }
            let m = &mut self.arena.actors[mon].mon;
            if m.mfrozen == 1 {
                // would unfreeze on next move
                (m.mfrozen, m.mcanmove) = (0, true);
            }
            if !m.msleeping && m.mcanmove {
                // C !helpless(mtmp)
                // mx: mon_arrive() might have sent mtmp into limbo
                let arrived = self.mon_arrive_from(mon, Arrival::WizArrive, Some(mtrack2), events);
                return arrived.then_some(mon);
            }
            // C: he stays where he was on the list
            let (actor, pack) = self.unlink_mon(mon)?;
            let back = MigratingMon {
                actor,
                pack,
                mux,
                muy,
                mtrack2,
                mtrack1,
                mtrack0,
            };
            self.migrating.insert(i, back);
            i += 1;
        }
        None
    }

    /// C `intervene()`: trouble for the poor shmuck who actually managed to
    /// do in the Wizard; on the Astral Plane neither nerves nor his return.
    // not modelled: hcolor of a hallucinating hero, from the display RNG (M8)
    // C: wizard.c intervene
    pub fn intervene(&mut self, events: &mut Vec<GameEvent>) {
        // C Is_astralevel: the endgame's level 1 (dungeon.lua "astral")
        let astral = self.current_branch == BranchId::ElementalPlanes && self.depth == 1;
        let which = if astral { self.rnd(4) } else { self.rn2(6) };
        // cases 0 and 5 don't apply on the Astral level
        match which {
            0 | 1 => say(events, Messages::vaguely_nervous(self.locale)),
            2 => {
                if !self.blind() {
                    say(events, &Messages::black_glow("black", self.locale));
                }
                self.rndcurse(events);
            }
            3 => self.aggravate(events),
            4 => {
                self.nasty(None, events);
            }
            5 => self.resurrect(events),
            _ => {}
        }
    }

    /// C `wizdeadorgone()`: the Wizard leaves play, dead or out of the
    /// dungeon; the hero becomes a demigod.
    // C: wizard.c wizdeadorgone
    pub fn wizdeadorgone(&mut self) {
        self.attack.no_of_wizards = self.attack.no_of_wizards.wrapping_sub(1); // C unsigned
        if !self.plight.uevent.udemigod {
            self.plight.uevent.udemigod = true;
            self.plight.udg_cnt = self.rn1(250, 50) as u32;
        }
    }
}

/// C `mon_has_amulet` of a monster on `migrating_mons`: its own pack, not
/// what lies in its containers.
fn migrant_has_amulet(mm: &MigratingMon) -> bool {
    let carried = mm
        .pack
        .iter()
        .filter(|(_, it)| !matches!(it.location, ItemLocation::InContainer(_)));
    carried
        .into_iter()
        .any(|(_, it)| crate::actions::items::is_real_amulet(it))
}
