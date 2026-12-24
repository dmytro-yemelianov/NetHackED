//! C zap.c `zap_over_floor`'s first half: what a ray does to a web, ice,
//! water, lava, a fountain and iron bars, card W1.

use nethacked_data::attack_tables::{ZT_ACID, ZT_COLD, ZT_FIRE, ZT_LIGHTNING, ZT_POISON_GAS};
use nethacked_data::mondata::is_swimmer;
use nethacked_data::Prop;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::{Messages, ZapLine};
use nethacked_types::{Coord, DbUnder, Tile, TrapType, COLNO, ROWNO};

use crate::attack_state::PlnMsg;
use crate::events::GameEvent;
use crate::mtrap::mintrapflags::NO_TRAP_FLAGS;
use crate::object_timers::ObjectTimerKind;
use crate::shk::SHOP_BARS_COST;
use crate::sight::UTrapType;
use crate::throw::zap_pos;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `zap_over_floor`'s switch: what the ray of `kind` does to the terrain
    /// at `at`; the change to its range.
    // C: zap.c zap_over_floor
    pub(super) fn ray_over_terrain(
        &mut self,
        at: Coord,
        (kind, damgtype): (i32, i32),
        shopdamage: &mut bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        match damgtype {
            ZT_FIRE => return self.fire_over_floor(at, kind, events),
            ZT_COLD => {
                let tile = self.level.get_tile(at);
                if self.is_pool(at) || tile.is_lava() {
                    return self.cold_over_liquid(at, events);
                } else if tile.is_ice() {
                    // Already ice here, so just firm it up: only ice that is
                    // already timed is affected
                    let melt_time = self.spot_time_left(at, ObjectTimerKind::MeltIceAway);
                    if melt_time != 0 {
                        self.spot_stop_timers(at, ObjectTimerKind::MeltIceAway);
                        self.start_melt_ice_timeout(at, melt_time);
                    }
                }
            }
            // poison gas with range 1: the breath of a green dragon or an
            // iron golem, a series of 1x1 clouds
            ZT_POISON_GAS if zap_pos(self.level.get_tile(at)) => {
                self.create_gas_cloud(at, 1, 8, events);
            }
            ZT_LIGHTNING | ZT_ACID if *self.level.get_tile(at) == Tile::IronBars => {
                return self.ray_over_bars(at, (kind, damgtype), shopdamage, events);
            }
            _ => {}
        }
        0
    }

    /// `zap_over_floor` of fire: a web burns, ice melts, water boils away.
    // C: zap.c zap_over_floor
    fn fire_over_floor(&mut self, at: Coord, kind: i32, events: &mut Vec<GameEvent>) -> i32 {
        let see_it = self.cansee(at);
        if self.level.traps.get(&at).map(|t| t.trap_type) == Some(TrapType::Web) {
            // a burning web is too flimsy to notice if you can't see it
            if see_it {
                self.norep(events, ZapLine::WebBurns.text(self.locale));
            }
            self.delfloortrap(at, events);
        }
        if self.level.get_tile(at).is_ice() {
            self.melt_ice(at, None, events);
        } else if self.is_pool(at) {
            return self.fire_over_water(at, kind, events);
        } else if matches!(self.level.get_tile(at), Tile::Fountain { .. }) {
            let size = self.rnd(3) as i32;
            self.create_gas_cloud(at, size, 0, events); // 1..3, no damage
            if see_it {
                say(events, ZapLine::SteamBillows.text(self.locale));
            }
            self.dryup(at, kind > 0, events);
            return -1;
        }
        0
    }

    /// `zap_over_floor` of fire over water: steam, and a pool becomes a pit;
    /// on the Plane of Water some of it boils.
    // C: zap.c zap_over_floor
    fn fire_over_water(&mut self, at: Coord, kind: i32, events: &mut Vec<GameEvent>) -> i32 {
        let see_it = self.cansee(at);
        if self.is_waterlevel() {
            // no steam cloud: air bubble movement and gas regions don't understand each other
            if see_it || !self.deaf() {
                self.norep(events, Messages::some_water_boils(self.locale));
            }
            return 0; // it is never a POOL
        }
        let size = self.rnd(5) as i32;
        self.create_gas_cloud(at, size, 0, events); // 1..5, no damage
        let msggiven = self.last_msg(events) == PlnMsg::EnvelopedInGas;
        let pool = *self.level.get_tile(at) == Tile::Pool;
        if pool {
            self.level.set_tile(at, Tile::Room);
            self.maketrap(at, TrapType::Pit, events);
        }
        let line = match (see_it, pool) {
            (true, true) => Some(ZapLine::Evaporates),
            (true, false) => Some(ZapLine::SomeEvaporates),
            _ if !self.deaf() => Some(ZapLine::HissingGas),
            _ => (kind >= 0).then_some(ZapLine::Uneventful),
        };
        if let Some(line) = line.filter(|_| !msggiven) {
            self.norep(events, line.text(self.locale));
        }
        if !pool {
            return 0;
        }
        let mon = self.m_at(at);
        if let Some(mon) = mon {
            self.swimmer_surfaces(mon);
        }
        // if water walking, swimming or breathing water, maybe fall into the
        // new pit
        if at == self.hero_coord() {
            self.dotrap(at, NO_TRAP_FLAGS, events);
        } else if let Some(mon) = mon {
            self.mintrap(mon, NO_TRAP_FLAGS, events);
        }
        -3
    }

    /// Eels at least are forced out of hiding.
    fn swimmer_surfaces(&mut self, mon: nethacked_arena::ActorId) {
        if self.mdat(mon).is_some_and(is_swimmer) {
            self.arena.actors[mon].mon.mundetected = false;
        }
    }

    /// `zap_over_floor` of cold over water or lava: it freezes.
    // C: zap.c zap_over_floor
    fn cold_over_liquid(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> i32 {
        let tile = self.level.get_tile(at).clone();
        let (lava, lavawall) = (tile.is_lava(), tile == Tile::LavaWall);
        let see_it = self.cansee(at);
        let chance = (5 + i32::from(self.level.flags.temperature) * 10).max(2);
        if tile.is_waterwall() && !lavawall || lavawall && self.rn2(chance as u32) != 0 {
            // For now, don't let WATER freeze.
            if see_it {
                let line = Messages::freezes_for_a_moment(lavawall, self.locale);
                say(events, line);
            } else if let Some(you) = self.you_hear() {
                say(events, &Messages::hears_crackling(you, true, self.locale));
            }
            return -1000; // stop
        }
        let (what, moat) = (self.waterbody_name(at), self.is_moat(at));
        self.level.set_tile(at, self.frozen(at, &tile));
        if lavawall {
            let (x, y) = (at.x as i32, at.y as i32);
            let (last_x, last_y) = (COLNO as i32 - 1, ROWNO as i32 - 1);
            self.fix_wall_spines(
                0.max(x - 1),
                0.max(y - 1),
                last_x.min(x + 1),
                last_y.min(y + 1),
            );
        }
        self.bury_objs(at, events);
        if see_it {
            if lava {
                self.norep(events, ZapLine::LavaSolidifies.text(self.locale));
            } else if moat {
                self.norep(events, &Messages::bridged_with_ice(what, self.locale));
            } else {
                self.norep(events, ZapLine::WaterFreezes.text(self.locale));
            }
        } else if let Some(you) = self.you_hear().filter(|_| !lava) {
            say(events, &Messages::hears_crackling(you, false, self.locale));
        }
        if at == self.hero_coord() {
            self.hero_in_frozen_liquid(events);
        } else if let Some(mon) = self.m_at(at) {
            self.swimmer_surfaces(mon);
        }
        if !lava {
            self.start_melt_ice_timeout(at, 0);
            self.obj_ice_effects(at, true);
        }
        -3
    }

    /// The square of `tile` once it froze; a raised drawbridge spans ice, or floor that was lava.
    // C: zap.c zap_over_floor
    fn frozen(&self, at: Coord, tile: &Tile) -> Tile {
        let lava = tile.is_lava();
        match *tile {
            Tile::Drawbridge { open, dir, .. } => {
                let under = if lava { DbUnder::Floor } else { DbUnder::Ice };
                Tile::Drawbridge { open, dir, under }
            }
            Tile::LavaWall => self.lava_wall_solid(at),
            _ if lava => Tile::Room,
            Tile::Pool => Tile::Ice { was_moat: false },
            _ => Tile::Ice { was_moat: true },
        }
    }

    /// A wall of lava that solidifies: of the wall it stands in.
    // C: zap.c zap_over_floor
    fn lava_wall_solid(&self, at: Coord) -> Tile {
        let wall = |dy: i32| {
            crate::monmove::isok(at.x as i32, at.y as i32 + dy).is_some_and(|c| {
                matches!(
                    self.level.get_tile(c),
                    Tile::Wall { .. } | Tile::DrawbridgeWall
                )
            })
        };
        let horizontal = !(wall(-1) || wall(1));
        Tile::wall(horizontal)
    }

    /// The hero where the water or the lava became solid.
    // C: zap.c zap_over_floor
    fn hero_in_frozen_liquid(&mut self, events: &mut Vec<GameEvent>) {
        if self.plight.uinwater {
            // leave the no longer existent water
            self.set_uinwater(false, events);
            self.plight.uundetected = false;
            // C calls docrt() here; the frontends draw every step
            self.vision.full_recalc = true;
        } else if self.plight.utrap != 0 && self.plight.utraptype == UTrapType::Lava {
            let pw = self.uprop(Prop::PassesWalls);
            if pw.intrinsic != 0 || pw.extrinsic != 0 {
                say(events, ZapLine::ThroughRock.text(self.locale));
                self.reset_utrap(true, events);
            } else {
                let turns = self.rn1(50, 20) as u32;
                self.set_utrap(turns, UTrapType::InFloor);
                say(events, ZapLine::StuckInRock.text(self.locale));
            }
        }
    }

    /// `zap_over_floor` of acid or lightning over iron bars.
    // C: zap.c zap_over_floor
    fn ray_over_bars(
        &mut self,
        at: Coord,
        (kind, damgtype): (i32, i32),
        shopdamage: &mut bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let acid = damgtype == ZT_ACID;
        if !acid && self.rn2(10) != 0 {
            return 0;
        }
        let intact = self.level.sq(at).nondiggable;
        if self.cansee(at) {
            let line = Messages::iron_bars_melt(acid, intact, self.locale);
            self.norep(events, line);
        }
        if intact {
            return 0; // but nothing actually happens...
        }
        self.dissolve_bars(at, events);
        if !self.in_rooms(at, SHOPBASE).is_empty() {
            self.add_damage(at, if kind >= 0 { SHOP_BARS_COST } else { 0 });
            *shopdamage |= kind >= 0;
        }
        -3
    }
}
