//! The holes a monster escapes by (C muse.c `use_defensive`): a trap door or
//! hole it jumps into, and the pit or hole it digs, card T1.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::is_flyer;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Locale, Tile, TrapType};

use super::defensive::DefUse;
use super::escape::MIGR_RANDOM;
use crate::events::GameEvent;
use crate::memory::trapname;
use crate::mon_types::MTrap;
use crate::monmove::gait::gait;
use crate::mtrap::mintrapflags::FORCEBUNGLE;
use crate::trap::pits::is_hole;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `migrate_to_level(mtmp, ledger_no(&u.uz) + 1, MIGR_RANDOM, 0)`.
    // C: muse.c use_defensive
    fn falls_to_next_level(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let to = (self.current_branch, self.depth + 1);
        self.migrate_to_level(mon, to, (MIGR_RANDOM, None), events);
    }

    /// The line of the pit or the `hole` that `mon` has dug under it.
    // C: muse.c use_defensive
    fn mon_has_dug(&self, mon: ActorId, hole: bool, events: &mut Vec<GameEvent>) {
        let surface = self.surface(self.arena.actors[mon].coord);
        let who = self.monster_view(mon);
        let line = Messages::mon_has_dug(&who, hole, surface, self.locale);
        say(events, &line);
    }

    /// `use_defensive`'s trap door or hole (muse.c:1037-1064).
    // C: muse.c use_defensive
    pub(super) fn use_trapdoor(&mut self, u: DefUse, events: &mut Vec<GameEvent>) -> i32 {
        // trap doors on "bottom" levels of dungeons are rock-drop trap doors,
        // not holes in the floor. We check here for safety.
        if self.is_botlevel() {
            return 0;
        }
        self.m_flee(u, events);
        self.jump_to_trap(u, events);
        self.falls_to_next_level(u.mon, events);
        2
    }

    /// The monster jumps to the trap `find_defensive` found, which is no more
    /// concealed; where it is.
    // C: muse.c use_defensive
    pub(super) fn jump_to_trap(&mut self, u: DefUse, events: &mut Vec<GameEvent>) -> Coord {
        let mon = u.mon;
        let to = Coord::new_unchecked(self.attack.trapx as usize, self.attack.trapy as usize);
        if u.vis {
            let def = match self.locale {
                Locale::En => "jump",
                Locale::Uk => "стрибає",
            };
            let mdat = self.mdat(mon).map(gait);
            let verb = mdat.map_or(def.to_string(), |g| {
                Messages::locomotion(g, def, self.locale)
            });
            // C fakename[0] (decl.c:51)
            let verb = match self.locale {
                Locale::En => nethacked_i18n::grammar::vtense(Some("mon"), &verb),
                Locale::Uk => verb,
            };
            // not modelled: trapname's names for a hallucinating hero (M8)
            let ttyp = self.trap_at(to).unwrap_or(TrapType::Teleport);
            let (trap, view) = (trapname(ttyp), self.monster_view(mon));
            let line = match is_hole(ttyp) {
                true => Messages::mon_goes_into_trap(&view, &verb, trap, self.locale),
                false => Messages::moves_onto_trap(&view, &verb, trap, self.locale),
            };
            say(events, &line);
        }
        // if trap was in a concealed niche, it's no longer concealed
        self.reveal_trap(to, u.vis);
        // don't use rloc_to() because worm tails must "move"
        self.place_monster(mon, to); // remove_monster
        if self.arena.actors[mon].mon.wormno != 0 {
            self.worm_move(mon);
        }
        to
    }

    /// `use_defensive`'s wand of digging (muse.c:916-967).
    // C: muse.c use_defensive
    pub(super) fn use_digging(
        &mut self,
        u: DefUse,
        otmp: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let mon = u.mon;
        self.m_flee(u, events);
        self.mzapwand(mon, otmp, false, events);
        if u.oseen {
            self.makeknown(K::WAN_DIGGING);
        }
        let at = self.arena.actors[mon].coord;
        let tile = self.level.get_tile(at);
        let fixed = tile.is_furniture()
            || matches!(tile, Tile::Drawbridge { .. })
            || self.is_drawbridge_wall(at).is_some();
        if fixed || self.stairway_at(at).is_some() {
            say(events, Messages::digging_ray_ineffective(self.locale));
            return 2;
        }
        if !self.can_dig_down() && !self.level.sq(at).candig {
            return self.digs_only_a_pit(u, at, events);
        }
        if !self.maketrap(at, TrapType::Hole, events) {
            return 2;
        }
        self.recalc_block_point(at);
        self.seetrap(at);
        if u.vis {
            self.mon_has_dug(mon, true, events);
            let dives = self.mdat(mon).is_some_and(is_flyer);
            let who = self.monster_view(mon);
            say(
                events,
                &Messages::mon_goes_through(&who, dives, self.locale),
            );
        } else if let Some(you) = self.you_hear() {
            // not modelled: Soundeffect(se_crash_through_floor) (M8)
            let surface = self.surface(at);
            say(
                events,
                &Messages::hear_crash_through(you, surface, self.locale),
            );
        }
        self.fill_pit(at, events);
        // we made sure that there is a level for mtmp to go to
        self.falls_to_next_level(mon, events);
        2
    }

    /// [`Self::use_digging`] where the floor holds: a pit, which it falls in.
    // C: muse.c use_defensive
    fn digs_only_a_pit(&mut self, u: DefUse, at: Coord, events: &mut Vec<GameEvent>) -> i32 {
        // can't dig further if there's already a pit (or other trap)
        // here, or if pit creation fails for some reason
        if self.trap_at(at).is_some() || !self.maketrap(at, TrapType::Pit, events) {
            if u.vismon {
                let surface = self.surface(at);
                say(events, &Messages::too_hard_to_dig(surface, self.locale));
            }
            return 2;
        }
        // pit creation succeeded
        if u.vis {
            self.seetrap(at);
            self.mon_has_dug(u.mon, false, events);
        }
        self.fill_pit(at, events);
        self.recalc_block_point(at);
        match self.mintrap(u.mon, FORCEBUNGLE, events) {
            MTrap::Killed => 1,
            _ => 2,
        }
    }
}
