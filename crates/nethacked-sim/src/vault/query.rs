//! The vault questions of vault.c (card H0): the hero's vault, its guard,
//! his fake corridor, and the gold the hero hides from him.

use nethacked_arena::{ActorId, ActorRecord};
use nethacked_dungeon::room::{rtype::VAULT, ROOMOFFSET};
use nethacked_types::Coord;

use crate::mturn::post::MON_FLOOR;
use crate::shk::{cstr, on_level};
use crate::world::SimulationWorld;

/// C `GD_EATGOLD` (mextra.h:68): the guard saw the hero eat gold.
pub const GD_EATGOLD: u8 = 0x01;
/// C `GD_DESTROYGOLD` (mextra.h:69): the guard saw the hero destroy gold.
pub const GD_DESTROYGOLD: u8 = 0x02;

impl SimulationWorld {
    /// C `parkguard(grd)`: the guard, dead or as if so, leaves the map for
    /// <0,0> until his fake corridor is gone.
    // C: vault.c parkguard
    pub fn parkguard(&mut self, grd: ActorId) {
        if self.marks.polearm_hitmon == Some(grd) {
            self.marks.polearm_hitmon = None;
        }
        // C remove_monster and newsym of his square: the map is drawn from it
        let origin = Coord::new_unchecked(0, 0);
        if self.m_at(origin) != Some(grd) {
            self.place_monster(grd, origin);
        }
        // [grd->mx,my just got set to 0,0 by place_monster(), so this just
        // sets EGD(grd)->ogx,ogy to 0,0 too]
        let at = self.arena.actors[grd].coord;
        if let Some(egd) = self.arena.actors[grd].mon.egd.as_deref_mut() {
            (egd.ogx, egd.ogy) = (at.x as i16, at.y as i16);
        }
    }

    /// C `in_fcorridor(grd, x, y)`: `c` is a square of the guard's fake
    /// corridor.
    // C: vault.c in_fcorridor
    pub fn in_fcorridor(&self, grd: ActorId, c: Coord) -> bool {
        let Some(egrd) = self.arena.actors[grd].mon.egd.as_deref() else {
            return false;
        };
        (egrd.fcbeg..egrd.fcend).any(|fci| {
            let f = usize::try_from(fci).ok().and_then(|i| egrd.fakecorr.get(i));
            f.is_some_and(|f| c.x as i16 == f.fx && c.y as i16 == f.fy)
        })
    }

    /// C `findgd()`: the guard of this level, on it (perhaps parked at <0,0>,
    /// healed unless done) or else taken from those migrating to it and
    /// parked.
    // C: vault.c findgd
    pub fn findgd(&mut self) -> Option<ActorId> {
        let uz = self.u_uz();
        let here = |a: &ActorRecord| {
            a.mon.isgd
                && a.mon
                    .egd
                    .as_ref()
                    .is_some_and(|e| on_level(&e.gdlevel, &uz))
        };
        // this might find a guard parked at <0,0> since it'll be on fmon list
        if let Some(mtmp) = self
            .fmon()
            .into_iter()
            .find(|&m| here(&self.arena.actors[m]))
        {
            let m = &mut self.arena.actors[mtmp];
            let parked = m.coord.x == 0;
            if parked && !m.mon.egd.as_ref().is_some_and(|e| e.gddone) {
                m.hp = m.max_hp;
            }
            return Some(mtmp);
        }
        // if not on fmon, look for a guard waiting to migrate to this level
        let at = self.migrating.iter().position(|mm| here(&mm.actor))?;
        // take out of migrating_mons and place at <0,0>; simplified
        // mon_arrive()
        let mm = self.migrating.remove(at);
        let mtmp = self.put_back(mm);
        self.arrives_newest(mtmp);
        self.mon_track_clear(mtmp);
        let hero = self.hero_coord();
        let m = &mut self.arena.actors[mtmp];
        (m.mon.mux, m.mon.muy) = (hero.x as i16, hero.y as i16);
        m.coord = Coord::new_unchecked(0, 0); // not on map
        m.mon.mstate = MON_FLOOR; // C's place_monster, in parkguard: he is on fmon again
        self.parkguard(mtmp);
        Some(mtmp)
    }

    /// C `vault_occupied(array)`: the first vault of the rooms `array`, or 0.
    // C: vault.c vault_occupied
    pub fn vault_occupied(&self, array: &[u8]) -> u8 {
        let vault = |c: u8| {
            let idx = c.checked_sub(ROOMOFFSET).map(usize::from);
            idx.and_then(|i| self.svr_room(i))
                .is_some_and(|r| r.rtype == VAULT)
        };
        array.iter().copied().find(|&c| vault(c)).unwrap_or(0)
    }

    /// C `hidden_gold(even_if_unknown)`: the gold in the hero's containers
    /// (only those whose contents she knows, unless `even_if_unknown`).
    // C: vault.c hidden_gold
    pub fn hidden_gold(&self, even_if_unknown: bool) -> i64 {
        let mut value = 0;
        for obj in self.invent() {
            let known = self.arena.items[obj].obj.cknown;
            if self.has_contents(obj) && (known || even_if_unknown) {
                value += self.contained_gold(obj, even_if_unknown);
            }
        }
        // unknown gold stuck inside statues may cause some consternation...
        value
    }

    /// C `gd_sound()`: no vault guard is about, so footsteps may be heard.
    // C: vault.c gd_sound
    pub fn gd_sound(&mut self) -> bool {
        !(self.vault_occupied(cstr(&self.hero_rooms.urooms)) != 0 || self.findgd().is_some())
    }

    /// C `vault_gd_watching(activity)`: a guard on the map who sees the hero
    /// witnesses her eat or destroy gold.
    // C: vault.c vault_gd_watching
    pub fn vault_gd_watching(&mut self, activity: u8) {
        let Some(guard) = self.findgd() else {
            return;
        };
        let g = &self.arena.actors[guard];
        let watching = g.coord.x != 0 && g.mon.mcansee && self.m_canseeu(guard);
        if watching && (activity == GD_EATGOLD || activity == GD_DESTROYGOLD) {
            if let Some(egd) = self.arena.actors[guard].mon.egd.as_deref_mut() {
                egd.witness = activity;
            }
        }
    }
}
