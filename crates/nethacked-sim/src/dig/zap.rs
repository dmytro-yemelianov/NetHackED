//! The wand and the spell of digging (dig.c `zap_dig`): walls, doors, trees
//! and rock in the beam's way, the floor, the ceiling, and a pit beside the
//! hero's own.

use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Tile};

use super::work::DOORWAY;
use crate::actions::wand::Way;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::monmove::isok;
use crate::mtravel::is_pit;
use crate::shk::{SHOP_DOOR_COST, SHOP_WALL_COST};
use crate::trap::parts::Part;
use crate::trap::pits::{dir_180, xytodir};
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// A beam of digging on its way across the level.
struct DigBeam {
    /// C `digdepth`
    depth: i32,
    /// C `maze_dig`
    maze: bool,
    /// C `shopdoor`
    shopdoor: bool,
    /// C `shopwall`
    shopwall: bool,
}

impl SimulationWorld {
    /// C `zap_dig()`: digging by a wand's zap or a spell's cast, towards `way`.
    // C: dig.c zap_dig
    pub(crate) fn zap_dig(&mut self, way: Way, events: &mut Vec<GameEvent>) {
        let (dx, dy, dz) = way;
        if let Some(ustuck) = self.engulfer() {
            return self.zap_dig_engulfed(ustuck, events);
        }
        if dz != 0 {
            if !self.is_airlevel() && !self.is_waterlevel() && !self.plight.uinwater {
                self.zap_dig_updown(dz, events);
            }
            return;
        }
        let here = self.hero_coord();
        let pitdig = self.plight.in_pit() && self.trap_at(here).is_some();
        let mut beam = DigBeam {
            maze: self.is_maze_lev() && !self.is_earthlevel(),
            depth: self.rn1(18, 8),
            shopdoor: false,
            shopwall: false,
        };
        // not modelled: tmp_at of S_digbeam, the beam drawn on the map (M8)
        let mut at = isok(here.x as i32 + dx, here.y as i32 + dy);
        let mut flow = None;
        while let Some(sq) = at {
            beam.depth -= 1;
            if beam.depth < 0 {
                break;
            }
            if pitdig {
                let diridx = xytodir(dx, dy);
                if let Some(diridx) = diridx.filter(|_| !self.conjoined_pits(sq, here, false)) {
                    let before = isok(sq.x as i32 - dx, sq.y as i32 - dy);
                    flow = self.zap_adjacent_pit((before, sq), diridx, events);
                    break; // limited to the adjacent location only
                }
            } else if !self.zap_digs_square(sq, &mut beam, events) {
                break;
            }
            at = isok(sq.x as i32 + dx, sq.y as i32 + dy);
        }
        if let Some(pit) = flow.filter(|p| self.trap_at(*p).is_some_and(is_pit)) {
            let filltyp = self.fillholetyp(pit, true);
            self.pit_flow(pit, filltyp, events); // of a liquid only
        }
        if beam.shopdoor || beam.shopwall {
            let what = if beam.shopdoor { "destroy" } else { "dig into" };
            self.pay_for_damage(what, false, events);
        }
    }

    /// `zap_dig` up or down: a rock falls on her head, or a hole opens.
    // C: part of dig.c zap_dig
    fn zap_dig_updown(&mut self, dz: i32, events: &mut Vec<GameEvent>) {
        let (at, loc) = (self.hero_coord(), self.locale);
        let stairs = self.on_stairs(at);
        if dz > 0 && !stairs {
            self.watch_dig(None, at, true, events);
            self.dighole(false, true, None, events);
            return;
        }
        let ceiling = self.ceiling(at);
        if stairs {
            let ladder = self.on_ladder(at);
            say(events, &Messages::beam_bounces(ladder, ceiling, loc));
        }
        say(events, &Messages::loosen_a_rock(ceiling, loc));
        let head = self.body_part(self.player_id, Part::Head);
        say(events, &Messages::falls_on_your_head(head, loc));
        let helmet = self.worn.uarmh.is_some_and(|h| self.hard_helmet(h));
        let dmg = self.rnd(if helmet { 2 } else { 6 }) as i32;
        let dmg = maybe_half_phys(dmg, self.half_physical_damage());
        if self.losehp(dmg, Killer::an("falling rock"), events) {
            return;
        }
        let rock = self.mksobj_at(K::ROCK, at, false, false);
        self.xname_observe(rock); // set dknown, maybe bknown
        self.stackobj(rock, events);
    }

    /// `zap_dig` from a pit: a pit at `at`, `diridx` of hers, opens and joins
    /// it. The pit that a liquid may flow into: the square `before` it on the
    /// beam's way, a joined pit or hers, when `at` is a liquid.
    // C: part of dig.c zap_dig
    fn zap_adjacent_pit(
        &mut self,
        (before, at): (Option<Coord>, Coord),
        diridx: usize,
        events: &mut Vec<GameEvent>,
    ) -> Option<Coord> {
        let here = self.hero_coord();
        let mut flow = None;
        if !self.trap_at(at).is_some_and(is_pit) {
            match self.adj_pit_checks(at) {
                Ok(()) => {
                    // this can also result in a pool there
                    self.dighole(true, true, Some(at), events);
                }
                Err(Some(why)) => say(events, &Messages::adj_pit(why, self.locale)),
                Err(None) => {}
            }
        }
        if self.trap_at(at).is_some_and(is_pit) {
            self.join_pit(here, diridx);
            self.join_pit(at, dir_180(diridx));
            flow = Some(at);
        }
        let tile = self.level.get_tile(at);
        if tile.is_pool() || tile.is_lava() {
            flow = before;
        }
        flow
    }

    /// `zap_dig` across: the beam digs what is at `at`. Whether it goes on.
    // C: part of dig.c zap_dig
    fn zap_digs_square(
        &mut self,
        at: Coord,
        beam: &mut DigBeam,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let tile = self.level.get_tile(at).clone();
        if tile.is_closed_door() || matches!(tile, Tile::SecretDoor { .. }) {
            self.zap_razes_door(at, beam, events);
            return !beam.maze;
        }
        if !tile.is_obstructed() {
            return true;
        }
        if beam.maze {
            self.zap_digs_maze(at, &tile, beam, events);
            return false;
        }
        if !self.may_dig(at) {
            return false;
        }
        if tile.is_wall() {
            self.zap_shop_wall(at, beam);
            self.watch_dig(None, at, true, events);
            let cave = self.level.flags.is_cavernous_lev && !self.in_town(at);
            self.zap_opens(at, if cave { Tile::Corr } else { DOORWAY });
            beam.depth -= 2;
        } else if matches!(tile, Tile::Tree { .. }) {
            self.zap_opens(at, Tile::Room);
            beam.depth -= 2;
        } else {
            self.zap_opens(at, Tile::Corr);
            beam.depth -= 1;
        }
        true
    }

    /// `zap_dig`: a closed or a secret door is gone.
    // C: part of dig.c zap_dig
    fn zap_razes_door(&mut self, at: Coord, beam: &mut DigBeam, events: &mut Vec<GameEvent>) {
        if !self.in_rooms(at, SHOPBASE).is_empty() {
            self.add_damage(at, SHOP_DOOR_COST);
            beam.shopdoor = true;
        }
        if matches!(self.level.get_tile(at), Tile::SecretDoor { .. }) {
            self.level.get_tile_mut(at).reveal_secret_door();
            // C keeps the mask of the door there
            self.level.set_wall_info(at, 0);
            if let Some(sq) = self.level.sq.get_mut(&at) {
                sq.nondiggable = false;
                sq.candig = false;
            }
        } else if self.cansee(at) {
            say(events, Messages::door_is_razed(self.locale));
        }
        self.watch_dig(None, at, true, events);
        self.level.set_tile(at, DOORWAY);
        self.recalc_block_point(at); // vision
        beam.depth -= 2;
    }

    /// `zap_dig` on a level of mazes: one wall, tree or rock, if any.
    // C: part of dig.c zap_dig
    fn zap_digs_maze(
        &mut self,
        at: Coord,
        tile: &Tile,
        beam: &mut DigBeam,
        events: &mut Vec<GameEvent>,
    ) {
        if self.level.sq(at).nondiggable {
            if !self.blind() {
                let tree = matches!(tile, Tile::Tree { .. });
                let line = Messages::beam_is_resisted(tile.is_wall(), tree, self.locale);
                say(events, line);
            }
            return;
        }
        if tile.is_wall() {
            self.zap_shop_wall(at, beam);
        }
        let dug = match tile {
            Tile::Stone | Tile::SecretCorr => Tile::Corr,
            _ => Tile::Room,
        };
        self.zap_opens(at, dug);
    }

    /// `zap_dig`: the square becomes `dug`, with C's `flags` of 0.
    // C: part of dig.c zap_dig
    fn zap_opens(&mut self, at: Coord, dug: Tile) {
        self.level.set_tile(at, dug);
        if let Some(sq) = self.level.sq.get_mut(&at) {
            sq.nondiggable = false;
        }
        self.unblock_point(at); // vision
    }

    /// `zap_dig`: a shop's wall is hit.
    // C: part of dig.c zap_dig
    fn zap_shop_wall(&mut self, at: Coord, beam: &mut DigBeam) {
        if !self.in_rooms(at, SHOPBASE).is_empty() {
            self.add_damage(at, SHOP_WALL_COST);
            beam.shopwall = true;
        }
    }
}
