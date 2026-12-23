//! The guard's fake corridor and the vault's walls (C vault.c): the squares
//! he dug go back to what they were, and the walls of the vault are mended.

use nethacked_arena::{ActorId, FakeCorridor, ItemId, ItemLocation};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::monnam::noit_monnam_cap;
use nethacked_i18n::{Messages, VaultLine};
use nethacked_types::{Coord, ItemClass, Tile};

use crate::events::GameEvent;
use crate::mtravel::RLOC_MSG;
use crate::shk::on_level;
use crate::world::{say, SimulationWorld};

use super::typ::{self, tile_of, typ_of};

impl SimulationWorld {
    /// C `clear_fcorr(grd, forceshow)`: the squares of the guard's fake
    /// corridor go back to what they were, from its start, while the hero
    /// cannot see them (`forceshow`: even if she can) and no one stands on
    /// them. False when a square is left.
    // C: vault.c clear_fcorr
    pub(super) fn clear_fcorr(
        &mut self,
        grd: ActorId,
        mut forceshow: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // not modelled: program_state.stopprint, the end's lines the player
        // escaped (M8): `silently` is FALSE
        let silently = false;
        let uz = self.u_uz();
        if !self.egd(grd).is_some_and(|e| on_level(&e.gdlevel, &uz)) {
            return true;
        }
        let mut sawcorridor = false;
        while let Some(f) = self.fcorr_next(grd) {
            let fc = Coord::new_unchecked(f.fx as usize, f.fy as usize);
            let (dead, hero) = (self.deadmonster(grd), self.hero_coord());
            if (dead || !self.in_fcorridor(grd, hero)) && self.egd(grd).is_some_and(|e| e.gddone) {
                forceshow = true;
            }
            // not modelled: the ball and chain on the square (Punished, M7)
            if (hero == fc && !dead) || (!forceshow && self.couldsee(fc)) {
                return false;
            }
            if let Some(mtmp) = self.m_at(fc) {
                if self.arena.actors[mtmp].mon.isgd {
                    return false;
                }
                if self.arena.actors[mtmp].is_tame {
                    self.yelp(mtmp, events);
                }
                if !self.rloc(mtmp, RLOC_MSG, events) {
                    self.m_into_limbo(mtmp, events);
                }
            }
            sawcorridor |= self.fcorr_square_back(fc, f, events);
            if let Some(egrd) = self.egd_mut(grd) {
                egrd.fcbeg += 1;
            }
        }
        if sawcorridor && !silently {
            say(
                events,
                Messages::vault_line(VaultLine::CorridorDisappears, self.locale),
            );
        }
        // only if the hero is still alive (paygd -> mongone -> grddead at the
        // end of the game)
        let (here, hp) = (self.hero_coord(), self.arena.actors[self.player_id].hp);
        if typ::is_obstructed(typ_of(self.level.get_tile(here)).0) && hp > 0 && !silently {
            say(
                events,
                Messages::vault_line(VaultLine::EncasedInRock, self.locale),
            );
        }
        true
    }

    /// The square `fcbeg` of the guard's fake corridor, while any is left.
    fn fcorr_next(&self, grd: ActorId) -> Option<FakeCorridor> {
        let egrd = self.egd(grd)?;
        let fcbeg = usize::try_from(egrd.fcbeg).ok()?;
        (egrd.fcbeg < egrd.fcend).then(|| egrd.fakecorr.get(fcbeg).copied())?
    }

    /// `clear_fcorr` of one square: its terrain goes back, a trap and the
    /// light go with stone, an engraving goes. Whether the hero saw a
    /// corridor go.
    // C: vault.c clear_fcorr
    fn fcorr_square_back(
        &mut self,
        fc: Coord,
        f: FakeCorridor,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let saw = typ_of(self.level.get_tile(fc)).0 == typ::CORR && self.cansee(fc);
        self.level.set_tile(fc, tile_of(f.ftyp, f.flags));
        self.set_rm_flags(fc, f.flags);
        if typ::is_stwall(f.ftyp) {
            // destroy any trap here when the spot reverts to stone
            self.deltrap(fc, events);
            // undo scroll/wand/spell of light affecting this spot
            if f.ftyp == typ::STONE {
                self.blackout(fc);
            }
        }
        self.level.remove_engraving(fc);
        // not modelled: map_location, bypassing vision (display, M8)
        self.recalc_block_point(fc);
        self.vision.full_recalc = true;
        saw
    }

    /// C `blackout(x, y)`: the stone around a square of a removed corridor
    /// is dark again, and none of them has been seen from it.
    // not modelled: waslit (display, M8)
    // C: vault.c blackout
    pub(super) fn blackout(&mut self, c: Coord) {
        let around = (c.x as i32 - 1..=c.x as i32 + 1)
            .flat_map(|i| (c.y as i32 - 1..=c.y as i32 + 1).map(move |j| (i, j)));
        let mut stone: Vec<Coord> = around
            .filter_map(|(i, j)| crate::monmove::isok(i, j))
            .collect();
        for &at in &stone {
            self.unset_seenv(c, at);
        }
        stone.retain(|&at| *self.level.get_tile(at) == Tile::Stone);
        let Some(grid) = self.level.lit.as_mut() else {
            return; // without a light grid stone is dark (lit_at)
        };
        for at in stone {
            if let Some(lit) = grid.get_mut(at.x).and_then(|col| col.get_mut(at.y)) {
                *lit = false;
            }
        }
    }

    /// C `wallify_vault(grd)`: the squares of the vault's walls that are
    /// not walls, or hold gold, rocks or boulders, are walls again, but for
    /// the guard's corridor.
    // C: vault.c wallify_vault
    pub(super) fn wallify_vault(&mut self, grd: ActorId, events: &mut Vec<GameEvent>) {
        let Some(vlt) = self.egd(grd).and_then(|e| usize::try_from(e.vroom).ok()) else {
            return;
        };
        let Some(r) = self.room_box(vlt) else {
            return;
        };
        let (lox, hix, loy, hiy) = (r.lx - 1, r.hx + 1, r.ly - 1, r.hy + 1);
        let (mut fixed, mut movedgold) = (false, false);
        for x in lox..=hix {
            for y in loy..=hiy {
                // if not on the room boundary, skip ahead
                if x != lox && x != hix && y != loy && y != hiy {
                    continue;
                }
                let c = Coord::new_unchecked(x as usize, y as usize);
                if !self.vault_wall_broken(grd, c) {
                    continue;
                }
                movedgold |= self.vault_wall_cleared(grd, c, vlt, events);
                // not left or right side, must be top or bottom
                let typ = self.vault_wall_typ(vlt, c).unwrap_or(typ::HWALL);
                self.level.set_tile(c, tile_of(typ, 0));
                self.level.set_wall_info(c, 0);
                self.xy_set_wall_state(c); // set WM_MASK bits
                self.level.remove_engraving(c);
                // not modelled: newsym of the square as if in sight (display, M8)
                self.block_point(c);
                fixed = true;
            }
        }
        if movedgold || fixed {
            self.vault_mended(grd, movedgold, fixed, events);
        }
    }

    /// The `typ` of the square `c` of the walls of the vault `vroom`: a
    /// corner, or a horizontal or vertical wall; `None` off its walls.
    // C: vault.c invault, wallify_vault
    pub(super) fn vault_wall_typ(&self, vroom: usize, c: Coord) -> Option<i8> {
        let r = self.room_box(vroom)?;
        let (x, y) = (c.x as i32, c.y as i32);
        let (left, right) = (x == r.lx - 1, x == r.hx + 1);
        let (top, bottom) = (y == r.ly - 1, y == r.hy + 1);
        Some(match () {
            _ if left && top => typ::TLCORNER,
            _ if right && top => typ::TRCORNER,
            _ if left && bottom => typ::BLCORNER,
            _ if right && bottom => typ::BRCORNER,
            _ if top || bottom => typ::HWALL,
            _ if left || right => typ::VWALL,
            _ => return None,
        })
    }

    /// `wallify_vault`'s test of a square of the wall.
    // C: vault.c wallify_vault
    fn vault_wall_broken(&self, grd: ActorId, c: Coord) -> bool {
        let rubble = self.sobj_at(K::ROCK, c) || self.sobj_at(K::BOULDER, c);
        let broken = !typ::is_wall(typ_of(self.level.get_tile(c)).0) || self.g_at(c).is_some();
        (broken || rubble) && !self.in_fcorridor(grd, c)
    }

    /// `wallify_vault` of a square to wall up: a monster there leaves, gold
    /// goes into the vault, rocks and boulders become the wall and a trap
    /// goes. Whether gold moved.
    // C: vault.c wallify_vault
    fn vault_wall_cleared(
        &mut self,
        grd: ActorId,
        c: Coord,
        vlt: usize,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if let Some(mon) = self.m_at(c).filter(|&m| m != grd) {
            if self.arena.actors[mon].is_tame {
                self.yelp(mon, events);
            }
            if !self.rloc(mon, RLOC_MSG, events) {
                self.m_into_limbo(mon, events);
            }
        }
        // move gold at wall locations into the vault
        let gold = self.g_at(c);
        if let Some(gold) = gold {
            self.move_gold(gold, vlt, events);
        }
        // destroy rocks and boulders (subsume them into the walls); other
        // objects present stay intact and become embedded
        for otyp in [K::ROCK, K::BOULDER] {
            while let Some(rocks) = self.sobj_here(otyp, c) {
                self.arena.set_location(rocks, ItemLocation::Limbo);
                self.obfree(rocks);
            }
        }
        self.deltrap(c, events);
        gold.is_some()
    }

    /// `wallify_vault`'s lines: the guard's incantation, or a chant heard,
    /// and what it did.
    // C: vault.c wallify_vault
    fn vault_mended(
        &mut self,
        grd: ActorId,
        movedgold: bool,
        fixed: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let at = self.arena.actors[grd].coord;
        if self.in_fcorridor(grd, at) || self.cansee(at) {
            let who = noit_monnam_cap(&self.monster_view(grd), self.locale);
            say(events, &Messages::whispers_incantation(&who, self.locale));
        } else if let Some(you) = self.you_hear() {
            say(events, &Messages::distant_chant(you, self.locale));
        }
        if movedgold {
            say(
                events,
                Messages::vault_line(VaultLine::GoldMoved, self.locale),
            );
        }
        if fixed {
            say(
                events,
                Messages::vault_line(VaultLine::WallsRestored, self.locale),
            );
        }
    }

    /// C `restfakecorr(grd)`: the hero seems to have left the corridor; once
    /// it is gone, so is the guard.
    // C: vault.c restfakecorr
    pub(super) fn restfakecorr(&mut self, grd: ActorId, events: &mut Vec<GameEvent>) {
        if self.clear_fcorr(grd, false, events) {
            self.arena.actors[grd].mon.isgd = false; // dmonsfree() should delete this mon
            self.mongone(grd, events);
        }
    }

    /// C `move_gold(gold, vroom)`: gold from the vault's wall to one of the
    /// vault's squares.
    // C: vault.c move_gold
    pub(super) fn move_gold(&mut self, gold: ItemId, vroom: usize, events: &mut Vec<GameEvent>) {
        // not modelled: newsym of the squares (display, M8)
        let Some(r) = self.room_box(vroom) else {
            return;
        };
        let nx = r.lx + self.rn2(2) as i32;
        let ny = r.ly + self.rn2(2) as i32;
        let at = Coord::new_unchecked(nx as usize, ny as usize);
        self.place_object(gold, at);
        self.stackobj(gold, events);
    }

    /// C `g_at(x, y)`: the gold on the floor at `c`.
    // C: invent.c g_at
    pub(super) fn g_at(&self, c: Coord) -> Option<ItemId> {
        let mut pile = self.arena.items_at_floor(c).into_iter();
        pile.find(|&id| self.oclass(id) == Some(ItemClass::Coin))
    }

    /// C `sobj_at(otyp, x, y)` as the object: the first of type `otyp` on
    /// the floor at `c`.
    // C: invent.c sobj_at
    pub(crate) fn sobj_here(&self, otyp: K, c: Coord) -> Option<ItemId> {
        let mut pile = self.arena.items_at_floor(c).into_iter();
        pile.find(|&id| self.otyp(id) == Some(otyp))
    }
}
