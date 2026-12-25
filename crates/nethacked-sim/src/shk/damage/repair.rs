//! The repair of one damaged square (card S2, C shk.c): `litter_getpos`, `litter_scatter` and
//! `repair_damage`. C's `litter_newsyms`, `newsym` of the squares that got something, has no
//! counterpart: the engine draws its map from the level.

use nethacked_arena::{ActorId, ItemLocation};
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::level::Damage;
use nethacked_i18n::{BallLine, Messages};
use nethacked_types::{Coord, DoorState, Tile, TrapType};

use crate::events::GameEvent;
use crate::memory::trapname;
use crate::monmove::isok;
use crate::props::effects::dist2;
use crate::throw::flight::closed_door;
use crate::throw::zap_pos;
use crate::vault::typ::{is_room, is_wall, tile_of, typ_of, DOOR};
use crate::walls::SVALL;
use crate::world::{say, SimulationWorld};

// C shk.c:4590-4592.
const LITTER_OPEN: u8 = 0x02;
const LITTER_INSHOP: u8 = 0x04;

/// C `x + horiz(i)`, `y + vert(i)` (shk.c:4593): the square `i` of the nine around `at`.
fn around(at: Coord, i: usize) -> Option<Coord> {
    isok(
        at.x as i32 + (i % 3) as i32 - 1,
        at.y as i32 + (i / 3) as i32 - 1,
    )
}

impl SimulationWorld {
    /// C `litter_getpos(litter, x, y, shkp)`: the open squares around a gap in the wall that
    /// is being repaired, and which are inside `shkp`'s shop; `None` with none of these, or
    /// with nothing to move.
    // C: shk.c litter_getpos
    fn litter_getpos(&self, at: Coord, shkp: ActorId) -> Option<[u8; 9]> {
        let mut litter = [0; 9];
        let mut k = 0; // number of adjacent shop spots
        let (typ, _) = typ_of(self.level.get_tile(at));
        if !self.arena.items_at_floor(at).is_empty() && !is_room(typ) {
            let shoproom = self.eshk(shkp).map_or(0, |e| e.shoproom) as u8;
            for (i, spot) in litter.iter_mut().enumerate() {
                let c = around(at, i).filter(|&c| i != 4 && zap_pos(self.level.get_tile(c)));
                let Some(c) = c else {
                    continue;
                };
                *spot = LITTER_OPEN;
                if self.inside_shop(c) == shoproom {
                    *spot |= LITTER_INSHOP;
                    k += 1;
                }
            }
        }
        (k > 0).then_some(litter)
    }

    /// C `litter_scatter(litter, x, y, shkp)`: what lies in the gap goes into the shop;
    /// boulders and rocks merge into the wall.
    // C: shk.c litter_scatter
    fn litter_scatter(
        &mut self,
        litter: &[u8; 9],
        at: Coord,
        shkp: ActorId,
        events: &mut Vec<GameEvent>,
    ) {
        if !self.plight.uswallow && self.bc_lies_at(at) {
            // take the easy way out and put ball&chain under hero
            if !self.deaf() && !self.muteshk(shkp) {
                say(events, Messages::ball_line(BallLine::JunkOut, self.locale));
            }
            self.unplacebc(events);
            self.placebc(events);
        }
        while let Some(&otmp) = self.arena.items_at_floor(at).first() {
            // Don't mess w/ boulders -- just merge into wall
            if matches!(self.otyp(otmp), Some(K::BOULDER | K::ROCK)) {
                self.arena.set_location(otmp, ItemLocation::Limbo);
                self.obfree(otmp);
                continue;
            }
            let mut trylimit = 10;
            let mut i = self.rn2(9) as usize;
            loop {
                i = (i + 1) % 9;
                trylimit -= 1;
                if trylimit == 0 || litter[i] & LITTER_INSHOP != 0 {
                    break;
                }
            }
            // we know shk isn't at <x,y> because repair is deferred in that situation
            let spot = around(at, i).filter(|_| litter[i] & (LITTER_OPEN | LITTER_INSHOP) != 0);
            let c = spot.unwrap_or(self.arena.actors[shkp].coord);
            // !costly_spot() happens if otmp is moved from wall to shop's "free spot", still
            // unpaid/on-bill; otherwise, it is being moved all the way into the shop so take
            // it off the bill
            if self.arena.items[otmp].obj.unpaid && self.costly_spot(c) {
                let oshk = if self.onbill(otmp, Some(shkp), true).is_some() {
                    Some(shkp)
                } else {
                    let owner = self.find_objowner(otmp, c);
                    owner.filter(|&o| self.onbill(otmp, Some(o), false).is_some())
                };
                if let Some(oshk) = oshk {
                    self.subfrombill(otmp, oshk, events);
                }
            }
            if self.arena.items[otmp].obj.no_charge
                && !self.costly_spot(c)
                && !self.costly_adjacent(Some(shkp), c)
            {
                self.arena.items[otmp].obj.no_charge = false;
            }
            self.place_object_with(otmp, c, events); // remove_object, place_object
        }
    }

    /// The trap at `at` is gone (C `repair_damage`'s `if (ttmp)`), with its engraving. A land
    /// mine or a bear trap goes into the shopkeeper's pack.
    // C: shk.c repair_damage
    fn repair_trap(
        &mut self,
        shkp: ActorId,
        at: Coord,
        ttyp: TrapType,
        catchup: bool,
        events: &mut Vec<GameEvent>,
    ) {
        // C ttmp->tseen
        let trap = self.level.traps.get(&at);
        let tseen = trap.is_none_or(|t| t.tseen);
        let kept = match ttyp {
            TrapType::Landmine => Some(K::LAND_MINE),
            TrapType::BearTrap => Some(K::BEARTRAP),
            _ => None,
        };
        let kept = kept.map(|otyp| {
            let otmp = self.mksobj(otyp, true, false);
            self.arena.items[otmp].quantity = 1;
            otmp
        });
        let keeper = &self.arena.actors[shkp];
        let near = self.canseemon(keeper) && dist2(at, keeper.coord) <= 2;
        if let Some(otmp) = kept.filter(|_| !catchup && near) {
            let what = self.ansimpleoname(otmp);
            let line = Messages::shk_untraps(&self.shknam_cap(shkp), &what, self.locale);
            say(events, &line);
        } else if !catchup && tseen && self.cansee(at) {
            let pit = matches!(ttyp, TrapType::Hole | TrapType::Pit | TrapType::SpikedPit);
            let line = Messages::shk_trap_mended(trapname(ttyp), pit, self.locale);
            say(events, &line);
        }
        if let Some(otmp) = kept {
            self.mpickobj(shkp, otmp, events);
        }
        self.deltrap(at, events);
        self.level.remove_engraving(at); // del_engr_at
    }

    /// C `repair_damage(shkp, tmp_dam, catchup)`: 0 the repair is postponed, 1 a silent
    /// repair, 2 a normal one, 3 a trap is gone.
    // C: shk.c repair_damage
    pub(super) fn repair_damage(
        &mut self,
        shkp: ActorId,
        dam: &Damage,
        catchup: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if !self.repairable_damage(dam, shkp) {
            return 0;
        }
        let at = dam.place;
        let seeit = self.cansee(at);
        let mut disposition = 1;
        if let Some(ttyp) = self.trap_at(at) {
            self.repair_trap(shkp, at, ttyp, catchup, events);
            if !catchup {
                disposition = 3;
            }
        }
        let tile = self.level.get_tile(at);
        let shut = matches!(tile, Tile::Door { state, .. }
            if !matches!(state, DoorState::NoDoor | DoorState::Broken));
        if is_room(dam.typ) || (dam.typ == typ_of(tile).0 && (dam.typ != DOOR || shut)) {
            // no terrain fix necessary (trap removal or manually repaired)
            return disposition;
        }
        let stop_picking = closed_door(tile) && self.picking_at(at);
        // door or wall repair; restore original terrain type and move any items away
        let mended = if dam.typ == DOOR {
            Tile::Door {
                state: DoorState::Closed, // arbitrary
                trapped: false,
            }
        } else {
            tile_of(dam.typ, dam.flags)
        };
        self.level.set_tile(at, mended);
        self.set_rm_flags(at, dam.flags);
        if let Some(litter) = self.litter_getpos(at, shkp) {
            self.litter_scatter(&litter, at, shkp, events);
        }
        self.level.remove_engraving(at); // del_engr_at
        self.block_point(at);
        if catchup {
            return 1; // repair occurred while off level so no messages
        }
        self.repair_lines(shkp, dam, seeit, events);
        if stop_picking {
            self.stop_occupation(events);
        }
        disposition.max(2)
    }

    /// What the hero notices of a wall or a door that is mended (shk.c:4821-4836).
    // C: shk.c repair_damage
    fn repair_lines(
        &mut self,
        shkp: ActorId,
        dam: &Damage,
        seeit: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let (loc, typ) = (self.locale, dam.typ);
        if seeit {
            if is_wall(typ) {
                // player sees actual repair process, so KNOWS it's a wall
                self.level.set_seenv(dam.place, SVALL);
                say(events, Messages::shk_wall_closes_up(loc));
            } else if typ == DOOR {
                say(events, Messages::shk_door_reappears(loc));
            }
        } else if is_wall(typ) {
            let shoproom = self.eshk(shkp).map_or(0, |e| e.shoproom) as u8;
            if self.inside_shop(self.hero_coord()) == shoproom {
                say(events, Messages::shk_claustrophobic(loc));
            } else if !self.deaf() && self.rn2(10) == 0 {
                self.norep(events, Messages::shk_acoustics_change(loc));
            }
        }
    }
}
