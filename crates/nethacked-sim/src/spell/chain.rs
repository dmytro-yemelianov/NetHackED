//! The spell of chain lightning (C spell.c `cast_chain_lightning`).

use nethacked_arena::MApType;
use nethacked_data::Prop;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, DamageType, Tile};

use crate::events::GameEvent;
use crate::mdeath::XKILL_GIVEMSG;
use crate::ray::{exclam, zt_spell};
use crate::throw::isok;
use crate::trap::pits::DIRS;
use crate::vault::typ::DOOR;
use crate::world::{say, SimulationWorld};

/// C `CHAIN_LIGHTNING_LIMIT` (spell.c): the squares one cast can cover.
const CHAIN_LIGHTNING_LIMIT: usize = 100;

/// C `AD_ELEC - 1`, the kind of the beam.
const ELEC: i32 = 5;

/// C `struct chain_lightning_zap`: a zap on its way through `at`.
#[derive(Clone, Copy)]
struct Zap {
    dir: usize,
    at: Coord,
    strength: u8,
}

impl SimulationWorld {
    /// C `cast_chain_lightning()`: lightning leaps from her in all
    /// directions, and on from each monster it hits; it avoids the peaceful.
    // not modelled: tmp_at, the drawing of the beams, and its color for a
    // hallucinating hero (M8)
    // C: spell.c cast_chain_lightning
    pub(super) fn cast_chain_lightning(&mut self, events: &mut Vec<GameEvent>) {
        if self.plight.uswallow {
            return; // C: TODO: damage the engulfer
        }
        let mut q: Vec<Zap> = Vec::new();
        // start by propagating in all directions from the caster
        let at = self.hero_coord();
        for dir in 0..DIRS.len() {
            let strength = 2;
            self.propagate_chain_lightning(&mut q, Zap { dir, at, strength });
        }
        let mut head = 0;
        while let Some(mut zap) = q.get(head).copied() {
            head += 1;
            self.chain_strikes(zap.at, events);
            // each zap propagates forwards with 1 less strength, and
            // diagonally with 0 strength; if it just hit a monster, the
            // diagonals have as much strength as the forwards zap
            if zap.strength == 0 {
                continue; // happens upon hitting a shock-resistant monster
            }
            zap.strength -= 1;
            self.propagate_chain_lightning(&mut q, zap);
            if zap.strength < 2 {
                zap.strength = 0;
            } else {
                // propagating past mons increases Pw cost a bit
                self.player_pw = self.player_pw.saturating_sub(1);
            }
            zap.dir = (zap.dir + 7) % 8; // DIR_LEFT
            self.propagate_chain_lightning(&mut q, zap);
            zap.dir = (zap.dir + 2) % 8; // DIR_RIGHT2
            self.propagate_chain_lightning(&mut q, zap);
        }
    }

    /// Damages a monster that was hit at `at`.
    // C: part of spell.c cast_chain_lightning
    fn chain_strikes(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let Some(mon) = self.m_at(at) else {
            return;
        };
        self.attack.notonhead = Some(self.arena.actors[mon].coord) != self.attack.bhitpos;
        // AD_ELEC can't destroy armor
        let (dmg, _) = self.zhitm(mon, zt_spell(ELEC), 2, events);
        let seen = self.canseemon(&self.arena.actors[mon]);
        if dmg != 0 {
            if self.deadmonster(mon) {
                self.xkilled(mon, XKILL_GIVEMSG, events);
            } else {
                let who = self.mon_nam(&self.arena.actors[mon]);
                say(events, &Messages::you_shock(&who, exclam(dmg), self.locale));
                // if a long worm, only map 'I' for its head
                if !seen && !self.attack.notonhead {
                    self.map_invisible(at);
                }
            }
        } else if seen {
            let who = self.ray_monnam(mon);
            say(events, &Messages::resists_shock(&who, self.locale));
        }
        if !self.deadmonster(mon) {
            // via_attack is false, else the others would see the hero attack
            // a peaceful; with context.forcefight wakeup finds a hider
            let hides = self.arena.actors[mon].mon.m_ap_type == MApType::Nothing;
            self.wakeup(mon, false, events);
            if hides {
                self.arena.actors[mon].mon.mundetected = false;
            }
        }
    }

    /// C `propagate_chain_lightning(clq, zap)`: the zap goes on by a square,
    /// if it can.
    // C: spell.c propagate_chain_lightning
    fn propagate_chain_lightning(&self, q: &mut Vec<Zap>, mut zap: Zap) {
        let (dx, dy) = DIRS[zap.dir];
        let (x, y) = (zap.at.x as isize, zap.at.y as isize);
        let Some(at) = isok(x + dx as isize, y + dy as isize) else {
            return;
        };
        zap.at = at;
        if q.len() >= CHAIN_LIGHTNING_LIMIT {
            return; // zap has covered too many squares
        }
        if !chain_lightning_pos(self.level.get_tile(at)) {
            return; // zap can't go to this square
        }
        let mon = self.m_at(at);
        if mon.is_some_and(|m| self.arena.actors[m].is_peaceful) {
            return; // chain lightning avoids peaceful and tame monsters
        }
        // a zap that hits a monster regains all its power; upon hitting a
        // shock-resistant one it can't continue any further
        if let Some(mon) = mon {
            let resists = self.resists_elem(mon, Prop::ShockRes);
            let spared = resists || self.defended(mon, DamageType::Elec);
            zap.strength = if spared { 0 } else { 3 };
        } else if zap.strength == 0 {
            return;
        }
        // The same square can't be chained to twice.
        if !q.iter().any(|z| z.at == at) {
            q.push(zap);
        }
    }
}

/// C `CHAIN_LIGHTNING_POS(x, y)` of a square of the map.
// C: spell.c CHAIN_LIGHTNING_POS
fn chain_lightning_pos(tile: &Tile) -> bool {
    match tile {
        Tile::Pool | Tile::Moat | Tile::Lava | Tile::Drawbridge { open: false, .. } => true,
        Tile::Door { .. } => !tile.is_closed_door(),
        _ => tile.typ() as i8 > DOOR, // SPACE_POS
    }
}
