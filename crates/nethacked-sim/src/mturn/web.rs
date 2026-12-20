//! A spider spins a web after its move (T1; C monmove.c `maybe_spin_web`,
//! `holds_up_web`, `count_webbing_walls`, `soko_allow_web`).

use nethacked_arena::ActorId;
use nethacked_data::mondata::webmaker;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Tile, TrapRecord, TrapState, TrapType};

use crate::events::GameEvent;
use crate::monmove::isok;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `maybe_spin_web(mon)`: a web spinner that is free to act may spin a
    /// web on its square; the more walls around and the fewer webs on the
    /// level, the likelier. `rn2(1000)` against the chance, then `d(4, 4)`
    /// turns until the next.
    // not modelled: add_damage of a web in a shop (M5c)
    // C: monmove.c maybe_spin_web
    pub(crate) fn maybe_spin_web(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        self.add_damage(self.arena.actors[mon].coord, 0);
        let Some(m) = self.arena.actors.get(mon) else {
            return;
        };
        let at = m.coord;
        let helpless = m.mon.msleeping || !m.mon.mcanmove;
        let Some(ptr) = self.mdat(mon) else {
            return;
        };
        if !webmaker(ptr) || helpless || m.mspec_used != 0 || self.trap_at(at).is_some() {
            return;
        }
        if !self.soko_allow_web(mon) {
            return;
        }
        let per_wall = if ptr.id == Some(M::GIANT_SPIDER) {
            15
        } else {
            5
        };
        let webs = self.count_traps(TrapType::Web);
        let prob = per_wall * (self.count_webbing_walls(at) + 1) - 3 * webs;
        if (self.rn2(1000) as i32) >= prob || !self.maketrap_web(at) {
            return;
        }
        self.arena.actors[mon].mspec_used = self.d(4, 4) as u8; // 4..16
        if self.cansee(at) {
            let m = &self.arena.actors[mon];
            let view = self.canspotmon(m).then(|| self.monster_view(mon));
            say(events, &Messages::spins_a_web(view.as_ref(), self.locale));
            if let Some(web) = self.level.traps.get_mut(&at) {
                web.state = TrapState::Revealed; // tseen
            }
        }
    }

    /// C `holds_up_web(x, y)`: off the map, rock or a wall, the stairs up,
    /// iron bars.
    // C: monmove.c holds_up_web
    fn holds_up_web(&self, x: i32, y: i32) -> bool {
        let Some(c) = isok(x, y) else {
            return true;
        };
        // IS_OBSTRUCTED; the loader gives iron bars and trees the Tile of stone
        match self.level.get_tile(c) {
            Tile::Stone | Tile::Wall { .. } | Tile::SecretDoor { .. } => true,
            Tile::Stairs { up } | Tile::BranchStairs { up, .. } => *up,
            _ => false,
        }
    }

    /// C `count_webbing_walls(x, y)`: of the four squares beside `c`, those
    /// that could hold up a web.
    // C: monmove.c count_webbing_walls
    fn count_webbing_walls(&self, c: Coord) -> i32 {
        let (x, y) = (c.x as i32, c.y as i32);
        [(x, y - 1), (x + 1, y), (x, y + 1), (x - 1, y)]
            .into_iter()
            .filter(|(x, y)| self.holds_up_web(*x, *y))
            .count() as i32
    }

    /// C `soko_allow_web(mon)`: no web that would spoil an unsolved Sokoban.
    // not modelled: Sokoban's rule, a web only where the spinner sees the
    // stairs up (sokoban_rules; M6)
    // C: monmove.c soko_allow_web
    fn soko_allow_web(&self, _mon: ActorId) -> bool {
        let _ = self.stairway_find_dir(true);
        true
    }

    /// C `count_traps(ttyp)`: the traps of a type on the level.
    // C: trap.c count_traps
    pub(crate) fn count_traps(&self, trap: TrapType) -> i32 {
        let webs = self.level.traps.values().filter(|t| t.trap_type == trap);
        webs.count() as i32
    }

    /// C `maketrap(x, y, WEB)` on a square without a trap: not on stairs,
    /// water, lava, an altar or a raised bridge. True when it made one.
    // C: trap.c maketrap
    fn maketrap_web(&mut self, at: Coord) -> bool {
        self.add_damage(at, crate::shk::SHOP_HOLE_COST);
        let ordinary = matches!(
            self.level.get_tile(at),
            Tile::Room
                | Tile::Corr
                | Tile::Door { .. }
                | Tile::Pit { .. }
                | Tile::Drawbridge { open: true }
                | Tile::Pool { frozen: true }
        );
        if !ordinary {
            return false;
        }
        let web = TrapRecord {
            id: at.x * 100 + at.y,
            trap_type: TrapType::Web,
            state: TrapState::Hidden,
            coord: at,
        };
        self.level.traps.insert(at, web);
        true
    }
}
