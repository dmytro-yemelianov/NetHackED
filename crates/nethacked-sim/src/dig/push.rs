//! Where a pushed boulder goes (hack.c `moverock_core`, `dopush`), card D2.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::{BoulderPlug, Messages};
use nethacked_types::{Coord, TrapRecord, TrapType, TrapVl};

use super::boulder::{Push, Pushed};
use crate::attributes::Attr;
use crate::carry_over::migr;
use crate::events::GameEvent;
use crate::monmove::isok;
use crate::trap::launch::{LAUNCH_KNOWN, ROLL};
use crate::uhitm::Shown;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `moverock_core` once nothing stops the boulder: a trap or water takes
    /// it, else it moves.
    // C: hack.c moverock_core
    pub(super) fn boulder_goes(&mut self, p: &Push, events: &mut Vec<GameEvent>) -> Pushed {
        // if a trap operates on the boulder, don't attempt to move any others
        // at this location
        if let Some(trap) = self.level.traps.get(&p.to).cloned() {
            match trap.trap_type {
                TrapType::Landmine if self.rn2(10) != 0 => self.pushed_on_mine(p, &trap, events),
                TrapType::Pit | TrapType::SpikedPit => self.boulder_in_pit(p, events),
                TrapType::Hole | TrapType::TrapDoor => self.boulder_plugs(p, &trap, events),
                TrapType::LevelTeleport => {
                    // 20% chance of picking current level
                    let newlev = self.random_teleport_level();
                    // if trap doesn't work, skip "disappears" message
                    if newlev == self.cur_depth() {
                        self.dopush(p, events);
                        return Pushed::Next;
                    }
                    self.pushed_teleports(p, &trap, Some(newlev), events);
                }
                TrapType::Teleport => self.pushed_teleports(p, &trap, None, events),
                TrapType::RollingBoulder => self.boulder_rolls(p, &trap, events),
                _ => return self.boulder_moves(p, events), // not affected by this trap
            }
            // -1 if another boulder is in hero's way, or 0 if she should
            // advance to the vacated position
            let another = self.sobj_here(K::BOULDER, p.from).is_some();
            return Pushed::Ends(if another { -1 } else { 0 });
        }
        self.boulder_moves(p, events)
    }

    // C: hack.c moverock_core
    fn boulder_moves(&mut self, p: &Push, events: &mut Vec<GameEvent>) -> Pushed {
        if !self.boulder_hits_pool(p.obj, p.to, true, events) {
            // C links it first in fobj before the push; `movobj` does so here
            self.dopush(p, events);
        }
        Pushed::Next
    }

    /// `moverock_core`'s LANDMINE, which went off.
    // C: hack.c moverock_core
    fn pushed_on_mine(&mut self, p: &Push, trap: &TrapRecord, events: &mut Vec<GameEvent>) {
        self.take_off_floor(p.obj, p.from);
        self.lay_down(p.obj, p.to, events);
        let loud = !self.deaf() || !self.blind();
        let what = self.pushed_name(p);
        let line = Messages::boulder_kaablamm(loud, &what, trap.madeby_u, self.locale);
        say(events, &line);
        self.blow_up_landmine(p.to, events);
        // if the boulder remains, it should fill the pit
        self.fill_pit(self.hero_coord(), events);
    }

    /// `moverock_core`'s PIT and SPIKED_PIT.
    // C: hack.c moverock_core
    fn boulder_in_pit(&mut self, p: &Push, events: &mut Vec<GameEvent>) {
        self.take_off_floor(p.obj, p.from);
        // vision kludge to get messages right; the pit will temporarily be
        // seen even if this is one among multiple boulders
        let kludge = !self.blind() && !self.cansee(p.to);
        if kludge {
            self.vision_recalc();
            self.vision.cansee.insert(p.to);
        }
        if !self.flooreffects(p.obj, p.to, "fall", events) {
            self.lay_down(p.obj, p.to, events);
        }
        if kludge {
            self.vision.cansee.remove(p.to);
        }
    }

    /// `moverock_core`'s HOLE and TRAPDOOR.
    // not modelled: Soundeffect (M8)
    // C: hack.c moverock_core
    fn boulder_plugs(&mut self, p: &Push, trap: &TrapRecord, events: &mut Vec<GameEvent>) {
        let (what, locale) = (self.pushed_name(p), self.locale);
        let line = if self.blind() {
            Messages::kerplunk(&what, locale)
        } else {
            let plug = match trap.trap_type {
                TrapType::TrapDoor => BoulderPlug::TrapDoor,
                _ => BoulderPlug::Hole,
            };
            Messages::boulder_plugs_hole(plug, &what, self.surface(p.to), locale)
        };
        say(events, &line);
        self.deltrap(p.to, events);
        self.useupf(p.obj, 1, events);
        self.recalc_block_point(p.from);
        self.bury_objs(p.to, events);
        let sq = self.level.sq.entry(p.to).or_default();
        (sq.nondiggable, sq.candig) = (false, true);
    }

    /// `moverock_core`'s TELEP_TRAP, or its LEVEL_TELEP to the depth `newlev`.
    // C: hack.c moverock_core
    fn pushed_teleports(
        &mut self,
        p: &Push,
        trap: &TrapRecord,
        newlev: Option<i32>,
        events: &mut Vec<GameEvent>,
    ) {
        self.rock_disappear_msg(p, events);
        match newlev {
            None => {
                let _ = self.rloco(p.obj, events);
            }
            Some(newlev) => {
                if p.costly {
                    self.stolen_value(p.obj, p.to, !trap.tseen, false, events);
                }
                self.obj_extract_self(p.obj);
                let (branch, dlevel) = self.get_level(newlev);
                let dst = (branch as i16, dlevel as i16);
                self.migrate_object(p.obj, dst, migr::RANDOM);
            }
        }
        self.recalc_block_point(p.from);
        self.seetrap(p.to);
    }

    // C: hack.c rock_disappear_msg
    fn rock_disappear_msg(&mut self, p: &Push, events: &mut Vec<GameEvent>) {
        let (steed, what) = (self.steed_who_pushes(), self.pushed_name(p));
        let line = Messages::boulder_disappears(steed.as_deref(), &what, self.locale);
        say(events, &line);
    }

    /// `moverock_core`'s ROLLING_BOULDER_TRAP: the boulder continues until it
    /// reaches one of the trap's launch spots or the edge of the map.
    // C: hack.c moverock_core
    fn boulder_rolls(&mut self, p: &Push, trap: &TrapRecord, events: &mut Vec<GameEvent>) {
        let launch2 = match trap.vl {
            TrapVl::Launch2(at) => Some(at),
            _ => None,
        };
        let mut end = p.to;
        while let Some(on) = isok(end.x as i32 + p.dir.0, end.y as i32 + p.dir.1) {
            end = on;
            if Some(end) == trap.launch || Some(end) == launch2 {
                break;
            }
        }
        let what = self.pushed_name(p);
        say(events, &Messages::boulder_rolls_away(&what, self.locale));
        self.feeltrap(p.to);
        let otyp = i32::from(K::BOULDER.0);
        self.launch_obj(otyp, p.from, end, ROLL | LAUNCH_KNOWN, events);
    }

    /// C `dopush(sx, sy, rx, ry, otmp, costly)`: the boulder moves on, with a
    /// line, exercise and the shop's bill.
    // not modelled: bldrpush_oid and bldrpushtime, two fields the engine
    // lacks: C repeats the line only after two turns without this push, here
    // it is not repeated right after itself (M8)
    // C: hack.c dopush
    fn dopush(&mut self, p: &Push, events: &mut Vec<GameEvent>) {
        let easypush = self.hero_throws_rocks();
        let (steed, what) = (self.steed_who_pushes(), self.pushed_name(p));
        let line = Messages::boulder_moves(steed.as_deref(), easypush, &what, self.locale);
        self.norep(events, &line);
        if steed.is_none() && !easypush {
            self.exercise(Attr::Str, true, events);
        }
        // Move the boulder *after* the message.
        if self.glyph_at(p.to) == Shown::Invisible {
            self.unmap_object(p.to);
        }
        self.movobj(p.obj, p.to, events);
        self.feel_if_blind(p.to, events);
        self.feel_if_blind(p.from, events);
        self.pushed_across_shop(p, events);
    }

    /// `dopush`'s bill of a boulder pushed across a shop's boundary.
    // C: hack.c dopush
    fn pushed_across_shop(&mut self, p: &Push, events: &mut Vec<GameEvent>) {
        let into = self.costly_spot(p.to);
        if p.costly && !into {
            // from inside shop to its boundary (or free spot)
            self.addtobill(p.obj, false, false, false, events);
            return;
        }
        if !self.is_unpaid(p.obj) {
            return;
        }
        let rooms = self.in_rooms(p.to, SHOPBASE);
        if !p.costly && into {
            let shkp = self.shop_keeper(rooms.first().copied().unwrap_or(0));
            if let Some(shkp) = shkp.filter(|&s| self.onshopbill(p.obj, Some(s), true)) {
                // from the free spot back into the shop
                self.subfrombill(p.obj, shkp, events);
                return;
            }
        }
        let owner = self.find_objowner(p.obj, p.from);
        if owner.is_some_and(|s| !self.damage_is_of(p.to, s)) {
            // fully out of the shop: the boulder is stolen
            self.stolen_value(p.obj, p.from, true, false, events);
        }
    }

    /// C `movobj(obj, ox, oy)`: `obj` of the floor lies at `to`.
    // C: hack.c movobj
    pub(crate) fn movobj(&mut self, obj: ItemId, to: Coord, events: &mut Vec<GameEvent>) {
        if let ItemLocation::Floor(from) = self.arena.items[obj].location {
            self.take_off_floor(obj, from);
            self.maybe_unhide_at(from, events);
        }
        self.lay_down(obj, to, events);
    }
}
