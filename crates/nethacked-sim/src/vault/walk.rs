//! The guard's walk (C vault.c `gd_move`): his warnings at the door, then
//! his corridor dug square by square toward his goal, the hero behind him.

use nethacked_arena::{ActorId, FakeCorridor};
use nethacked_dungeon::room::rtype::VAULT;
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::{GuardSays, Messages};
use nethacked_types::Coord;

use super::typ::{self, is_room, tile_of, CORR, DOOR, SCORR, STONE};
use crate::events::GameEvent;
use crate::mdeath::sticks;
use crate::monmove::isok;
use crate::mtravel::{RLOC_MSG, RLOC_NOMSG};
use crate::world::{say, SimulationWorld};

/// `gd_move`'s look around the guard: a square he can leave the hero at
/// as it is (C `goto newpos`), or one he opened, with its old `typ` (C
/// `goto proceed`).
enum Around {
    Free(Coord),
    Dug(Coord, i8),
}

impl SimulationWorld {
    /// `gd_move` of an angry guard: out of the vault, or his corridor, he
    /// teleports and lets the hero know; his corridor goes once he is off
    /// it.
    // C: vault.c gd_move
    pub(super) fn gd_move_hostile(
        &mut self,
        grd: ActorId,
        u_in_vault: bool,
        grd_in_vault: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let (at, hero) = (self.arena.actors[grd].coord, self.hero_coord());
        let corridor = self.in_fcorridor(grd, at) && !self.in_fcorridor(grd, hero);
        if !u_in_vault && (grd_in_vault || corridor) {
            let _ = self.rloc(grd, RLOC_MSG, events);
            self.wallify_vault(grd, events);
            if !self.in_fcorridor(grd, self.arena.actors[grd].coord) {
                let _ = self.clear_fcorr(grd, true, events);
            }
            self.gd_letknow(grd, events);
            return -1;
        }
        if !self.in_fcorridor(grd, at) {
            let _ = self.clear_fcorr(grd, true, events);
        }
        -1
    }

    /// `gd_move` of a guard at his door (`fcend == 1`): his warnings while
    /// the hero stays in the vault; a hero gone with gold sets him loose,
    /// one gone without it is let go.
    // C: vault.c gd_move
    pub(super) fn gd_move_at_door(
        &mut self,
        grd: ActorId,
        u_in_vault: bool,
        umoney: i64,
        u_carry_gold: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<i32> {
        let at = self.arena.actors[grd].coord;
        if u_in_vault && (u_carry_gold || self.gd_um_dist(at, 1)) {
            return Some(self.gd_warns(grd, umoney, u_carry_gold, events));
        }
        if u_in_vault {
            return None;
        }
        if u_carry_gold {
            // player teleported
            let _ = self.rloc(grd, RLOC_MSG, events);
            self.gd_door_back(grd, at); // guard corridor goes away
            self.arena.actors[grd].is_peaceful = false;
            self.gd_letknow(grd, events);
            return Some(-1);
        }
        if crate::props::effects::dist2(at, self.hero_coord()) <= 10 * 10 {
            self.gd_say_unless_deaf(GuardSays::WellBegone, events);
        }
        if let Some(egrd) = self.egd_mut(grd) {
            egrd.gddone = true;
        }
        Some(self.gd_move_cleanup(grd, false, false, events))
    }

    /// `gd_move`'s warnings at the door: "follow me" at the third, and at
    /// the seventh the guard attacks.
    // C: vault.c gd_move
    fn gd_warns(&mut self, grd: ActorId, umoney: i64, gold: bool, ev: &mut Vec<GameEvent>) -> i32 {
        let Some(egrd) = self.egd(grd) else {
            return 0;
        };
        let (warncnt, dropgoldcnt) = (egrd.warncnt, egrd.dropgoldcnt);
        if warncnt == 3 && !self.deaf() {
            // not modelled: SetVoice (M8)
            let what = gold.then_some(umoney == 0);
            let repeat = dropgoldcnt != 0 || !gold;
            say(ev, &Messages::follow_me(what, repeat, self.locale));
            if let Some(egrd) = self.egd_mut(grd).filter(|_| gold) {
                egrd.dropgoldcnt += 1;
            }
        }
        if warncnt == 7 {
            let at = self.arena.actors[grd].coord;
            self.gd_say_unless_deaf(GuardSays::WarnedKnave, ev);
            self.arena.actors[grd].is_peaceful = false;
            self.mnexto(grd, RLOC_NOMSG, ev);
            self.gd_door_back(grd, at);
            return -1;
        }
        // not fair to get mad when (s)he's fainted or paralyzed
        if !self.fainted() && !self.hero_helpless() {
            if let Some(egrd) = self.egd_mut(grd) {
                egrd.warncnt += 1;
            }
        }
        0
    }

    /// `gd_move`: the guard's door at `at` is the vault's wall again.
    // not modelled: newsym of the square (display, M8)
    // C: vault.c gd_move
    fn gd_door_back(&mut self, grd: ActorId, at: Coord) {
        let Some(f) = self.egd(grd).and_then(|e| e.fakecorr.first().copied()) else {
            return;
        };
        self.level.set_tile(at, tile_of(f.ftyp, f.flags));
        self.set_rm_flags(at, f.flags);
        self.recalc_block_point(at);
        self.level.remove_engraving(at);
    }

    /// `gd_move` of a guard in his corridor (`fcend > 1`): left behind, he
    /// vanishes; a hero who keeps her gold is told to drop it, then fought.
    // C: vault.c gd_move
    pub(super) fn gd_move_in_corridor(
        &mut self,
        grd: ActorId,
        u_in_vault: bool,
        u_carry_gold: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<i32> {
        let (at, hero) = (self.arena.actors[grd].coord, self.hero_coord());
        let egrd = self.egd(grd)?;
        let (fcend, gddone, warncnt) = (egrd.fcend, egrd.gddone, egrd.warncnt);
        let f0 = egrd.fakecorr.first().copied().unwrap_or_default();
        let left = fcend > 2 && self.in_fcorridor(grd, at) && !gddone;
        if left
            && !self.in_fcorridor(grd, hero)
            && self.typ_at(f0.fx.into(), f0.fy.into()) == f0.ftyp
        {
            let who = self.gd_name(grd);
            say(events, &Messages::confused_disappears(&who, self.locale));
            return Some(self.gd_move_cleanup(grd, false, true, events));
        }
        // cover a 'blind' spot
        if !(u_carry_gold && (self.in_fcorridor(grd, hero) || (fcend > 1 && u_in_vault))) {
            return None;
        }
        if at.x == 0 {
            self.restfakecorr(grd, events);
            return Some(-2);
        }
        let enraged = warncnt >= 6;
        if !enraged {
            if let Some(egrd) = self.egd_mut(grd) {
                egrd.warncnt = 6;
            }
        }
        if self.deaf() && !self.blind() {
            let (who, his) = (self.gd_name(grd), self.mhis(grd));
            say(
                events,
                &Messages::guard_gestures(&who, his, enraged, self.locale),
            );
        } else if !self.deaf() {
            let line = if enraged {
                GuardSays::SoBeIt
            } else {
                GuardSays::DropAllGold
            };
            self.gd_say(line, events);
        }
        if !enraged {
            return Some(0);
        }
        self.arena.actors[grd].is_peaceful = false;
        Some(-1)
    }

    /// `gd_move`'s last part: the gold in his corridor, the hero left
    /// behind, then the next square of his corridor.
    // C: vault.c gd_move
    pub(super) fn gd_move_on(
        &mut self,
        grd: ActorId,
        u_in_vault: bool,
        semi_dead: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let Some(egrd) = self.egd(grd) else {
            return 0;
        };
        let gddone = egrd.gddone;
        let corr = egrd.fakecorr.iter().take(egrd.fcend.max(0) as usize);
        let mut squares = corr.skip(egrd.fcbeg.max(0) as usize).map(|f| fc_at(*f));
        let gold = squares.find(|&c| self.g_at(c).is_some());
        // new gold can appear if it was embedded in stone and hero kicks it
        // (on even via wish and drop) so don't assume hero has been warned
        if let Some(gold) = gold.filter(|_| !gddone) {
            self.gd_pick_corridor_gold(grd, gold, events);
            if !self.arena.actors[grd].is_peaceful {
                return -1;
            }
            if let Some(egrd) = self.egd_mut(grd) {
                egrd.warncnt = 5;
            }
            return 0;
        }
        let at = self.arena.actors[grd].coord;
        if self.gd_um_dist(at, 1) || gddone {
            let stuck = self.plight.ustuck.is_some() && !self.youmonst_data().is_some_and(sticks);
            if !gddone && self.rn2(10) == 0 && !self.deaf() && !self.plight.uswallow && !stuck {
                self.gd_say(GuardSays::MoveAlong, events);
            }
            self.restfakecorr(grd, events);
            return 0; // didn't move
        }
        self.gd_dig(grd, u_in_vault, semi_dead, events)
    }

    /// `gd_move`: the guard's next square, found around him or toward his
    /// goal, opened, kept in his corridor; then his step.
    // C: vault.c gd_move
    fn gd_dig(
        &mut self,
        grd: ActorId,
        u_in_vault: bool,
        semi_dead: bool,
        ev: &mut Vec<GameEvent>,
    ) -> i32 {
        let at = self.arena.actors[grd].coord;
        let mut around = if u_in_vault {
            None
        } else {
            self.gd_look_around(grd, at)
        };
        let next = loop {
            // ggx, ggy are 0 until nextpos sets them
            let (n, typ, goal) = match around.take() {
                Some(Around::Free(n)) => return self.gd_newpos(grd, n, false, semi_dead, ev),
                Some(Around::Dug(n, typ)) => (n, typ, (0, 0)),
                None => self.gd_next_pos(grd, at),
            };
            match self.gd_proceed(grd, n, typ, goal, ev) {
                Ok(true) => break n,
                Ok(false) => continue, // a new goal: nextpos
                Err(r) => return r,
            }
        };
        self.gd_newpos(grd, next, true, semi_dead, ev)
    }

    /// `gd_move`'s look around (horizontal and vertical only) for a place
    /// to leave the hero alone: out of the vault and off his corridor.
    // C: vault.c gd_move
    fn gd_look_around(&mut self, grd: ActorId, at: Coord) -> Option<Around> {
        let (x, y) = (at.x as i32, at.y as i32);
        for nx in x - 1..=x + 1 {
            for ny in y - 1..=y + 1 {
                // (nx == x || ny == y) && (nx != x || ny != y)
                if (nx == x) == (ny == y) {
                    continue;
                }
                let Some(c) = isok(nx, ny) else {
                    continue;
                };
                let typ = self.typ_at(nx, ny);
                let open = !typ::is_stwall(typ) && !typ::is_pool(typ);
                if !open || self.in_fcorridor(grd, c) || !self.in_rooms(c, VAULT).is_empty() {
                    continue;
                }
                // seems we found a good place to leave him alone
                if let Some(egrd) = self.egd_mut(grd) {
                    egrd.gddone = true;
                }
                if typ::accessible(typ) {
                    return Some(Around::Free(c));
                }
                self.level
                    .set_tile(c, tile_of(if typ == SCORR { CORR } else { DOOR }, 0));
                self.level.remove_engraving(c);
                return Some(Around::Dug(c, typ));
            }
        }
        None
    }

    /// `gd_move`'s `nextpos`: a step toward the guard's goal, around the
    /// vault's wall; the square becomes a doorway into a room or a
    /// corridor. The square, its old `typ`, and the goal (C `ggx`, `ggy`).
    // C: vault.c gd_move
    fn gd_next_pos(&mut self, grd: ActorId, at: Coord) -> (Coord, i8, (i32, i32)) {
        let (x, y) = (at.x as i32, at.y as i32);
        let goal = self
            .egd(grd)
            .map_or((0, 0), |e| (i32::from(e.gdx), i32::from(e.gdy)));
        let (dx, mut dy) = ((goal.0 - x).signum(), (goal.1 - y).signum());
        let (mut nx, mut ny) = (x, y);
        if (goal.0 - x).abs() >= (goal.1 - y).abs() {
            nx += dx;
        } else {
            ny += dy;
        }
        let mut typ = self.typ_at(nx, ny);
        while typ != STONE {
            let (ex, ey) = (nx + nx - x, ny + ny - y);
            // in view of the above we must have IS_WALL(typ) or typ == POOL;
            // must be a wall here
            let room_past = isok(ex, ey).is_some() && is_room(self.typ_at(ex, ey));
            if room_past || (!(dy != 0 && nx != x || dx != 0 && ny != y) && is_room(typ)) {
                // ("I don't like this, but ..." for the room's own square)
                let c = Coord::new_unchecked(nx as usize, ny as usize);
                self.level.set_tile(c, tile_of(DOOR, typ::D_NODOOR));
                if let Some(e) = isok(ex, ey) {
                    self.level.remove_engraving(e);
                }
                return (c, typ, goal);
            }
            if dy != 0 && nx != x {
                (nx, ny) = (x, y + dy);
            } else if dx != 0 && ny != y {
                (nx, ny, dy) = (x + dx, y, 0);
            } else {
                break;
            }
            typ = self.typ_at(nx, ny);
        }
        let c = Coord::new_unchecked(nx as usize, ny as usize);
        self.level.set_tile(c, tile_of(CORR, 0));
        (c, typ, goal)
    }

    /// `gd_move`'s `proceed`: the opened square `n` lets light by and joins
    /// the corridor, unless it is the goal and the guard stands on it: then
    /// a new goal (`Ok(false)`), or with none he vanishes (`Err`).
    // not modelled: newsym of the square (display); panic("fakecorr
    // overflow"), which ends C's game: the square is not kept (M8)
    // C: vault.c gd_move
    fn gd_proceed(
        &mut self,
        grd: ActorId,
        n: Coord,
        typ: i8,
        goal: (i32, i32),
        events: &mut Vec<GameEvent>,
    ) -> Result<bool, i32> {
        self.unblock_point(n); // doesn't block light
        let at = self.arena.actors[grd].coord;
        let xy = |c: Coord| (c.x as i32, c.y as i32);
        if xy(n) != goal || xy(at) != goal {
            let flags = typ::typ_of(self.level.get_tile(n)).1;
            let Some(egrd) = self.egd_mut(grd) else {
                return Ok(true);
            };
            let fcend = egrd.fcend.max(0) as usize;
            if let Some(fcp) = egrd.fakecorr.get_mut(fcend) {
                let (fx, fy) = (n.x as i16, n.y as i16);
                *fcp = FakeCorridor {
                    fx,
                    fy,
                    ftyp: typ,
                    flags,
                };
            }
            egrd.fcend += 1;
            return Ok(true);
        }
        if self.egd(grd).is_none_or(|e| e.gddone) {
            return Ok(true);
        }
        // We're stuck, so try to find a new destination.
        match self.find_guard_dest(Some(grd), events) {
            Some(d) if xy(d) != goal => {
                if let Some(egrd) = self.egd_mut(grd) {
                    (egrd.gdx, egrd.gdy) = (d.x as i16, d.y as i16);
                }
                Ok(false)
            }
            _ => {
                let who = monnam_cap(&self.monster_view(grd), self.locale);
                say(events, &Messages::confused_disappears(&who, self.locale));
                Err(self.gd_move_cleanup(grd, false, true, events))
            }
        }
    }

    /// `gd_move`'s `newpos`: the guard steps to `n`, picks up the gold of a
    /// square he opened, and his corridor behind the hero goes.
    // not modelled: newsym of his square (display, M8)
    // C: vault.c gd_move
    fn gd_newpos(
        &mut self,
        grd: ActorId,
        n: Coord,
        newspot: bool,
        semi_dead: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.gd_mv_monaway(grd, n, events);
        if self.egd(grd).is_some_and(|e| e.gddone) {
            return self.gd_move_cleanup(grd, semi_dead, false, events);
        }
        let at = self.arena.actors[grd].coord;
        if let Some(egrd) = self.egd_mut(grd) {
            (egrd.ogx, egrd.ogy) = (at.x as i16, at.y as i16); // update old positions
        }
        self.place_monster(grd, n);
        if newspot && self.g_at(n).is_some() {
            // if there's gold already here (most likely from mineralize()),
            // pick it up now so that guard doesn't later think hero dropped
            // it and give an inappropriate message
            self.mpickgold(grd, events);
            if self.canspotmon(&self.arena.actors[grd]) {
                let who = monnam_cap(&self.monster_view(grd), self.locale);
                say(events, &Messages::picks_up_some_gold(&who, self.locale));
            }
        }
        self.restfakecorr(grd, events);
        1
    }
}

/// The square of a fake corridor's entry.
pub(super) fn fc_at(f: FakeCorridor) -> Coord {
    Coord::new_unchecked(f.fx.max(0) as usize, f.fy.max(0) as usize)
}
