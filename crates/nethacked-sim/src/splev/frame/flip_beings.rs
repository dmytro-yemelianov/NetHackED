//! C `sp_lev.c` `flip_level`: the objects, the monsters with the places they know, and the hero.

use nethacked_arena::{ActorRecord, Egd, ItemLocation, MCoord};

use nethacked_types::Coord;

use super::flip::Flip;
use crate::shk::on_level;
use crate::world::SimulationWorld;

impl Flip {
    fn mcoord(&self, cc: &mut MCoord) {
        self.place(&mut cc.x, &mut cc.y);
    }

    /// A priest's altar, or a shopkeeper's place and the door of his shop. Whether it was
    /// either.
    fn keeper(&self, mtmp: &mut ActorRecord) -> bool {
        let (priest, shk) = (mtmp.mon.ispriest, mtmp.mon.isshk);
        if let Some(epri) = mtmp.mon.epri.as_mut().filter(|_| priest) {
            self.mcoord(&mut epri.shrpos);
        } else if let Some(eshk) = mtmp.mon.eshk.as_mut().filter(|_| shk) {
            self.mcoord(&mut eshk.shk);
            self.mcoord(&mut eshk.shd);
        }
        priest || shk
    }

    /// The squares a vault's guard knows: his goal, where he was, and his corridor.
    // C: sp_lev.c flip_vault_guard
    fn vault_guard(&self, egd: &mut Egd) {
        let turn = |x: &mut i16, y: &mut i16| {
            if self.in_area((*x).into(), (*y).into()) {
                let (nx, ny) = self.xy((*x).into(), (*y).into());
                (*x, *y) = (nx as i16, ny as i16);
            }
        };
        turn(&mut egd.gdx, &mut egd.gdy);
        turn(&mut egd.ogx, &mut egd.ogy);
        let used = egd.fcbeg.max(0) as usize..egd.fcend.max(0) as usize;
        for corr in egd.fakecorr.get_mut(used).into_iter().flatten() {
            turn(&mut corr.fx, &mut corr.fy);
        }
    }
}

impl SimulationWorld {
    /// The objects on the floor and under it; their order stays.
    // C: sp_lev.c flip_level, objects and buried objects
    pub(super) fn flip_objects(&mut self, flip: &Flip) {
        for otmp in self.arena.items.values_mut() {
            if let ItemLocation::Floor(at) | ItemLocation::Buried(at) = &mut otmp.location {
                *at = flip.coord(*at);
            }
        }
    }

    /// Whether some of the hero, her ball and her chain are inside the area
    /// and some outside: both then go to her new spot.
    // C: sp_lev.c flip_level, extras
    pub(super) fn ball_partly_flipped(&self, flip: &Flip) -> bool {
        if !self.punished() || self.ball_is_free() {
            return false;
        }
        let hero = self.hero_coord();
        let within = |c: Coord| flip.in_area(c.x as i32, c.y as i32);
        let chain = self.worn.uchain.and_then(|c| self.floor_of(c));
        let ball = within(self.ball_on_floor().unwrap_or(hero));
        ball != within(chain.unwrap_or(hero)) || ball != within(hero)
    }

    /// The monsters of the level, and with `extras` those who left it and will come back.
    // C: sp_lev.c flip_level, monsters
    pub(super) fn flip_monsters(&mut self, flip: &Flip, extras: bool) {
        for id in self.arena.fmon_order() {
            if id == self.player_id {
                continue;
            }
            let mtmp = &mut self.arena.actors[id];
            if let Some(egd) = mtmp.mon.egd.as_mut().filter(|_| extras && mtmp.mon.isgd) {
                flip.vault_guard(egd);
            }
            // a guard who is off the map (column 0) is outside the area too
            if !flip.in_area(mtmp.coord.x as i32, mtmp.coord.y as i32) {
                continue;
            }
            mtmp.coord = flip.coord(mtmp.coord);
            flip.mcoord(&mut mtmp.mon.mgoal);
            if flip.keeper(mtmp) || mtmp.mon.wormno == 0 {
                continue;
            }
            if flip.vertical() {
                self.flip_worm_segs_vertical(id, flip.miny as isize, flip.maxy as isize);
            }
            if flip.horizontal() {
                self.flip_worm_segs_horizontal(id, flip.minx as isize, flip.maxx as isize);
            }
        }
        if extras {
            self.flip_migrating(flip);
        }
    }

    // C: sp_lev.c flip_level, the migrating monsters
    fn flip_migrating(&mut self, flip: &Flip) {
        let uz = self.u_uz();
        for away in &mut self.migrating {
            let mtmp = &mut away.actor;
            let mon = &mut mtmp.mon;
            if let Some(egd) = mon.egd.as_mut().filter(|_| mon.isgd) {
                if on_level(&uz, &egd.gdlevel) {
                    flip.vault_guard(egd);
                    continue;
                }
            }
            let of_here = |home: Option<&nethacked_arena::DLevel>| {
                home.is_some_and(|home| on_level(&uz, home))
            };
            if (mon.ispriest && of_here(mon.epri.as_ref().map(|e| &e.shrlevel)))
                || (mon.isshk && of_here(mon.eshk.as_ref().map(|e| &e.shoplevel)))
            {
                flip.keeper(mtmp);
            }
        }
    }

    /// The hero, where she travels to and what she digs at.
    // C: sp_lev.c flip_level, extras
    pub(super) fn flip_hero(&mut self, flip: &Flip) {
        let here = self.hero_coord();
        if flip.in_area(here.x as i32, here.y as i32) {
            let to = flip.coord(here);
            if let Some(hero) = self.arena.actors.get_mut(self.player_id) {
                hero.coord = to;
            }
            (self.plight.ux0, self.plight.uy0) = (to.x as i16, to.y as i16);
        }
        let (x, y) = &mut self.move_ctx.travelcc;
        flip.place(x, y);
        if let Some(pos) = &mut self.carry.digging.pos {
            *pos = flip.coord(*pos);
        }
    }
}
