//! The god of a temple strikes the hero who harms his priest (card T1, C
//! priest.c `ghod_hitsu`).

#![allow(clippy::ptr_arg)] // the seams keep C's `events` vector for their callers

use nethacked_arena::ActorId;
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_i18n::{GodRoar, Messages};
use nethacked_types::{Coord, DamageType, Tile};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::mcastu::bz_m_spell;
use crate::monmove::lined::Boulders;
use crate::ray::bz_ofs_ad;
use crate::world::{say, SimulationWorld};

use super::name::RoomBox;

impl SimulationWorld {
    /// C `ghod_hitsu(priest)`: the god of the temple the hero is in, whose
    /// priest she harmed, roars and casts a bolt of lightning at her from his
    /// altar, or from a wall of the temple in line with her.
    // C: priest.c ghod_hitsu
    pub fn ghod_hitsu(&mut self, priest: ActorId, events: &mut Vec<GameEvent>) {
        let roomno = self.temple_occupied(&self.hero_rooms.urooms);
        if roomno == 0 || !self.has_shrine(Some(priest)) {
            return;
        }
        let Some(epri) = self.arena.actors[priest].mon.epri.clone() else {
            return;
        };
        let altar = Coord::new_unchecked(epri.shrpos.x as usize, epri.shrpos.y as usize);
        let Some(troom) = self.room_box(usize::from(roomno - ROOMOFFSET)) else {
            return;
        };
        let Some(at) = self.ghod_aim(altar, troom) else {
            return;
        };
        let roar = match self.rn2(3) {
            0 => GodRoar::Suffer,
            1 => GodRoar::Servant,
            _ => GodRoar::Profane,
        };
        // C a_gname_at(ax, ay): has_shrine found the altar
        let god = match self.level.get_tile(altar) {
            Tile::Altar { align } | Tile::HighAltar { align } => self.align_gname(Some(*align)),
            _ => return,
        };
        say(events, &Messages::god_roars(&god, roar, self.locale));
        let Some(elec) = bz_ofs_ad(DamageType::Elec) else {
            return;
        };
        // bolt of lightning cast by unspecified monster
        let oldcurrwand = self.attack.current_wand.take();
        let oldbuzzer = self.attack.buzzer.take();
        // C sgn(gt.tbx), sgn(gt.tby) of the last linedup: hero - (x, y)
        let u = self.hero_coord();
        let dx = (u.x as i32 - at.x as i32).signum();
        let dy = (u.y as i32 - at.y as i32).signum();
        self.buzz(bz_m_spell(elec), 6, at, dx, dy, events);
        self.attack.buzzer = oldbuzzer;
        self.attack.current_wand = oldcurrwand;
        self.exercise(Attr::Wis, false, events);
    }

    /// `ghod_hitsu`'s square of the bolt: the altar when it is in line with
    /// the hero, else a wall of the temple across from the door she stands
    /// in, or one of four at random; `None` when that is not in line either.
    // C: priest.c ghod_hitsu
    fn ghod_aim(&mut self, altar: Coord, troom: RoomBox) -> Option<Coord> {
        let u = self.hero_coord();
        if u != altar && self.linedup(u, altar, Boulders::Ignore) {
            return Some(altar);
        }
        let (ux, uy) = (u.x as i32, u.y as i32);
        let (mut x, mut y) = (altar.x as i32, altar.y as i32);
        if matches!(self.level.get_tile(u), Tile::Door { .. }) {
            if ux == troom.lx - 1 {
                (x, y) = (troom.hx, uy);
            } else if ux == troom.hx + 1 {
                (x, y) = (troom.lx, uy);
            } else if uy == troom.ly - 1 {
                (x, y) = (ux, troom.hy);
            } else if uy == troom.hy + 1 {
                (x, y) = (ux, troom.ly);
            }
        } else {
            (x, y) = match self.rn2(4) {
                0 => (ux, troom.ly),
                1 => (ux, troom.hy),
                2 => (troom.lx, uy),
                _ => (troom.hx, uy),
            };
        }
        let at = Coord::new_unchecked(x as usize, y as usize);
        self.linedup(u, at, Boulders::Ignore).then_some(at)
    }
}
