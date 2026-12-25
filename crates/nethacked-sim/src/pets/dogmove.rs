//! A pet's turn (P2; C dogmove.c `dog_move`, `finish_meating`).

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_data::mondata::*;
use nethacked_dungeon::Posed;
use nethacked_i18n::{monnam, objnam, LeashLine, Messages};
use nethacked_types::{Buc, Coord};

use super::goal::{gdist, DogGoal};
use crate::events::GameEvent;
use crate::mon_types::{DogFood, MMove, MmFlags, MonSquare};
use crate::monmove::flags::{ALLOW_M, ALLOW_MDISP, ALLOW_TRAPS, ALLOW_U};
use crate::monmove::gait::gait;
use crate::monmove::isok;
use crate::props::effects::dist2;
use crate::steed::Dismount;
use crate::trap::pits::{xytodir, DIRS};
use crate::world::{say, SimulationWorld};

/// The square a pet chose (C's `nix`, `niy`, `chi`), and what it does there.
#[derive(Debug, Clone, Copy)]
struct Choice {
    to: Coord,
    /// `chi`: the index in `mfndpos`'s list.
    chi: Option<usize>,
    /// `cursemsg[chi]`: it steps reluctantly onto a cursed object.
    reluctant: bool,
    /// `do_eat`: the food it eats there.
    eat: Option<ItemId>,
}

/// What `dog_move` knows when it weighs the squares.
struct Weigh<'a> {
    mon: ActorId,
    has_edog: bool,
    after: bool,
    goal: DogGoal,
    udist: i64,
    whappr: bool,
    data: &'a [MonSquare],
    uncursedcnt: usize,
    better_with_displacing: bool,
}

impl SimulationWorld {
    /// C `dog_move(mon, after)`: a pet's step: hunger, what it carries and
    /// what lies here, the goal, the squares, the choice, the ranged attack,
    /// the step, the meal. `after` is the extra move of a fast pet.
    // C: dogmove.c dog_move
    pub fn dog_move(&mut self, mon: ActorId, after: bool, events: &mut Vec<GameEvent>) -> MMove {
        let (has_edog, udist, whappr) = match self.dog_move_head(mon, events) {
            Ok(head) => head,
            Err(done) => return done,
        };
        let om = self.arena.actors[mon].coord;
        let Some(goal) = self.dog_goal(mon, after, udist, whappr) else {
            return MMove::Nothing;
        };
        if self.conflict() && !self.resist_conflict(mon) && !has_edog {
            // the guardian angel has been affected by conflict
            self.lose_guardian_angel(Some(mon), events);
            return MMove::Died;
        }
        let allowflags = self.mon_allowflags(mon);
        let data = self.mfndpos(mon, allowflags);
        let goal_at = Coord::new(goal.at.x.max(0) as usize, goal.at.y.max(0) as usize);
        let better_with_displacing = goal_at.is_some_and(|g| self.should_displace(mon, &data, g));
        let w = Weigh {
            mon,
            has_edog,
            after,
            goal,
            udist,
            whappr,
            uncursedcnt: self.uncursed_squares(&data),
            data: &data,
            better_with_displacing,
        };
        let choice = match self.weigh_squares(&w, events) {
            Ok(choice) => choice,
            Err(done) => return done,
        };
        if choice.eat.is_none() {
            // a pet that has attacked nothing may shoot before it moves
            let ranged = self.pet_ranged_attk(mon, false, events);
            if ranged != MMove::Nothing {
                return ranged;
            }
        }
        self.newdogpos(mon, om, choice, &data, events)
    }

    /// The head of `dog_move`: hunger, then what it carries and what lies
    /// here. `Err` ends the move; else whether it is a pet with its
    /// extension, `udist` and whether the hero whistled lately.
    // C: dogmove.c dog_move
    fn dog_move_head(
        &mut self,
        mon: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> Result<(bool, i64, bool), MMove> {
        let m = &self.arena.actors[mon];
        let has_edog = m.tameness > 0 && m.mon.edog.is_some();
        if !has_edog && !m.mon.isminion {
            return Err(MMove::Nothing); // C: impossible("dog_move for non-pet?")
        }
        let om = m.coord;
        if has_edog && self.dog_hunger(mon, events) {
            return Err(MMove::Died); // starved
        }
        let mut udist = dist2(om, self.hero_coord());
        // let steeds eat and maybe throw rider during Conflict
        if self.is_usteed(mon) {
            if self.conflict() && !self.resist_conflict(mon) {
                self.dismount_steed(Dismount::Thrown, events);
                return Err(MMove::Moved);
            }
            udist = 1;
        } else if udist == 0 {
            return Err(MMove::Nothing); // maybe tamed while the hero was swallowed
        }
        if !has_edog {
            return Ok((false, udist, false));
        }
        let ate = self.dog_invent(mon, udist, events);
        // dead, or off the map (C mon_offmap, monst.h:255: `mstate != MON_FLOOR`)
        let m = self.arena.actors.get(mon);
        match ate {
            _ if m.is_none_or(|m| m.hp == 0) => return Err(MMove::Died),
            _ if ate == 2 || m.is_some_and(|m| m.mon.mstate != 0) => return Err(MMove::Done),
            1 => return Err(MMove::Moved), // eating something
            _ => {}
        }
        let edog = self.arena.actors[mon].mon.edog.as_ref();
        let whistletime = edog.map_or(0, |e| e.whistletime);
        Ok((true, udist, self.scheduler.turn as i64 - whistletime < 5))
    }

    /// Normally pets don't step on cursed items, but they will if there is no
    /// other choice: the squares with no cursed object and no monster in the
    /// way.
    // C: dogmove.c dog_move
    fn uncursed_squares(&self, data: &[MonSquare]) -> usize {
        let blocked =
            |s: &MonSquare| self.m_at(s.at).is_some() && s.info & (ALLOW_M | ALLOW_MDISP) == 0;
        data.iter()
            .filter(|s| !blocked(s) && !self.cursed_object_at(s.at))
            .count()
    }

    /// The loop over the squares: a fight or a push ends the move (`Err`);
    /// else the chosen square.
    // C: dogmove.c dog_move
    fn weigh_squares(&mut self, w: &Weigh, events: &mut Vec<GameEvent>) -> Result<Choice, MMove> {
        let om = self.arena.actors[w.mon].coord;
        let mut c = Choice {
            to: om,
            chi: None,
            reluctant: false,
            eat: None,
        };
        let (mut chcnt, mut nidist) = (0u32, gdist(om, w.goal.at));
        for (i, s) in w.data.iter().enumerate() {
            let n = s.at;
            match self.meets(w, s, events) {
                Some(Err(done)) => return Err(done),
                Some(Ok(())) => continue,
                None => {}
            }
            let (cursed, food) = self.pile_for_pet(w, n);
            if let Some(obj) = food {
                // it might eat it even when it conceals a cursed object
                return Ok(Choice {
                    to: n,
                    chi: Some(i),
                    reluctant: false,
                    eat: Some(obj),
                });
            }
            let leashed = self.arena.actors[w.mon].mon.mleashed;
            if cursed && !leashed && w.uncursedcnt > 0 && self.rn2(13 * w.uncursedcnt as u32) != 0 {
                continue;
            }
            if self.backtracks(w, n) {
                continue;
            }
            let ndist = gdist(n, w.goal.at);
            let j = (ndist - nidist) * i64::from(w.goal.appr);
            let stays = c.to == om;
            if (j == 0 && {
                chcnt += 1;
                self.rn2(chcnt) == 0
            }) || j < 0
                || (j > 0 && !w.whappr && ((stays && self.rn2(3) == 0) || self.rn2(12) == 0))
            {
                (c.to, nidist, c.chi, c.reluctant) = (n, ndist, Some(i), cursed);
                if j < 0 {
                    chcnt = 0;
                }
            }
        }
        Ok(c)
    }

    /// The first tests of a square: a guardian keeps close; a monster there
    /// is fought or pushed aside (`Err` ends the move); a square the hero
    /// kicked, one behind a boulder in Sokoban and a trap seen are left
    /// (`Ok`). `None` when the square is still a choice.
    // C: dogmove.c dog_move
    fn meets(
        &mut self,
        w: &Weigh,
        s: &MonSquare,
        events: &mut Vec<GameEvent>,
    ) -> Option<Result<(), MMove>> {
        let n = s.at;
        // a guardian tries to stay close by choice
        let j = dist2(n, self.hero_coord());
        // leashed, it stays near
        if self.arena.actors[w.mon].mon.mleashed && j > 4 {
            return Some(Ok(()));
        }
        if !w.has_edog && j > 16 && j >= w.udist {
            return Some(Ok(()));
        }
        if s.info & ALLOW_M != 0 && self.m_at(n).is_some() {
            return Some(self.fights(w.mon, w.after, n, events).map_or(Ok(()), Err));
        }
        if s.info & ALLOW_MDISP != 0 && w.better_with_displacing {
            if let Some(mtmp2) = self.m_at(n).filter(|_| !self.undesirable_disp(w.mon, n)) {
                return Some(Err(self.pet_pushes(w.mon, mtmp2, events)));
            }
        }
        if self.m_avoid_kicked_loc(w.mon, n) || self.m_avoid_soko_push_loc(w.mon, n) {
            return Some(Ok(()));
        }
        if s.info & ALLOW_TRAPS == 0 || self.trap_at(n).is_none() {
            return None;
        }
        if self.arena.actors[w.mon].mon.mleashed {
            if !self.deaf() {
                self.whimper(w.mon, events);
            }
            return None;
        }
        // it avoids a harmful trap she has seen, but may have to pass one to
        // follow the hero
        (self.trap_seen_at(n) && self.rn2(40) != 0).then_some(Ok(()))
    }

    /// A seen trap at `n` (C `t_at(nx, ny)->tseen`); an open pit of the map
    /// is in sight.
    pub(crate) fn trap_seen_at(&self, n: Coord) -> bool {
        match self.level.traps.get(&n) {
            Some(t) => t.tseen,
            None => self.trap_at(n).is_some(),
        }
    }

    /// A pet eschews cursed objects and likes dog food: whether the pile at
    /// `n` has a cursed object (before its food), and the food it eats there.
    // C: dogmove.c dog_move
    fn pile_for_pet(&mut self, w: &Weigh, n: Coord) -> (bool, Option<ItemId>) {
        if !w.has_edog {
            return (false, None); // a minion is not interested
        }
        let can_reach_food = self.could_reach_item(w.mon, n);
        let mut cursed = false;
        for obj in self.arena.items_at_floor(n) {
            if self.arena.items[obj].buc == Buc::Cursed {
                cursed = true;
                continue;
            }
            if !can_reach_food {
                continue;
            }
            let otyp = self.dogfood(w.mon, obj);
            let hungrytime = self.arena.actors[w.mon]
                .mon
                .edog
                .as_ref()
                .map_or(0, |e| e.hungrytime);
            let hungry = hungrytime <= self.scheduler.turn as i64;
            if otyp < DogFood::Manfood && (otyp < DogFood::Accfood || hungry) {
                return (false, Some(obj));
            }
        }
        (cursed, None)
    }

    /// Less backtracking to its own track, when it is not leashed and more
    /// than five squares from the hero: `rn2(MTSZ * (k - j))` for each match.
    // C: dogmove.c dog_move
    fn backtracks(&mut self, w: &Weigh, n: Coord) -> bool {
        let m = &self.arena.actors[w.mon];
        if m.mon.mleashed || m.coord.chebyshev_distance(self.hero_coord()) <= 5 {
            return false;
        }
        let k = if w.has_edog {
            w.uncursedcnt
        } else {
            w.data.len()
        };
        // C `MTSZ` (monst.h:109) is the length of `mtrack`
        let track = m.mon.mtrack;
        let mtsz = track.len();
        for (j, t) in track.iter().enumerate().take(mtsz.min(k.saturating_sub(1))) {
            let here = (i64::from(t.x), i64::from(t.y)) == (n.x as i64, n.y as i64);
            if here && self.rn2((mtsz * (k - j)) as u32) != 0 {
                return true;
            }
        }
        false
    }

    /// `newdogpos`: the step to the chosen square, an attack on the hero if
    /// that is where it is, the line of a reluctant step, and the meal.
    // C: dogmove.c dog_move
    fn newdogpos(
        &mut self,
        mon: ActorId,
        om: Coord,
        c: Choice,
        data: &[MonSquare],
        events: &mut Vec<GameEvent>,
    ) -> MMove {
        if c.to == om {
            if self.arena.actors[mon].mon.mleashed && dist2(om, self.hero_coord()) > 4 {
                self.leash_drags(mon, om, events);
            }
            return MMove::Moved;
        }
        let info = c.chi.map_or(0, |i| data[i].info);
        if info & ALLOW_U != 0 {
            if self.arena.actors[mon].mon.mleashed {
                // play it safe
                let his = self.mhis(mon);
                let who = monnam::monnam_cap(&self.monster_view(mon), self.locale);
                self.leash_says(LeashLine::BreaksLoose(&who, his), events);
                self.m_unleash(mon, false, events);
            }
            self.mattacku(mon, events);
            return MMove::Done;
        }
        if !self.m_in_out_region(mon, c.to, events) {
            return MMove::Moved;
        }
        if self.m_digweapon_check(mon, c.to, events) {
            return MMove::Nothing;
        }
        // insert a worm_move() if worms ever begin to eat things
        let wasseen = self.canseemon(&self.arena.actors[mon]);
        self.arena.actors[mon].coord = c.to;
        if c.reluctant && (wasseen || self.canseemon(&self.arena.actors[mon])) {
            self.steps_reluctantly(mon, c.to, events);
        }
        self.mon_track_add(mon, om);
        // it must know that it eats before it moves, and eats after
        if let Some(obj) = c.eat {
            if self.dog_eat(mon, obj, om, false, true, events) == 2 {
                return MMove::Died;
            }
        }
        MMove::Moved
    }

    /// An incredible kludge, but the only way to keep pooch near after it
    /// spends time eating or in a trap: the leash pulls it next to the hero.
    // C: dogmove.c dog_move
    fn leash_drags(&mut self, mon: ActorId, om: Coord, events: &mut Vec<GameEvent>) {
        let u = self.hero_coord();
        let step = |to: usize, from: usize| (to as i32 - from as i32).signum();
        let (dx, dy) = (step(om.x, u.x), step(om.y, u.y));
        let mut squares = vec![(u.x as i32 + dx, u.y as i32 + dy)];
        if let Some(i) = xytodir(dx, dy) {
            // C's dirtocoord() gives the direction alone, so these two loops
            // try squares at the corner of the map; a range that wraps is empty
            squares.extend(((i + 7) % 8..(i + 1) % 8).map(|j| DIRS[j]));
            squares.extend(((i + 6) % 8..(i + 2) % 8).map(|j| DIRS[j]));
        }
        let cc = squares.into_iter().find_map(|(x, y)| {
            let at = isok(x, y)?;
            self.goodpos_mon(at, mon, MmFlags::NONE).then_some(at)
        });
        // C asks for <nix,niy>, where it stands
        if !self.m_in_out_region(mon, om, events) {
            return;
        }
        self.place_monster(mon, cc.unwrap_or(om));
        self.set_apparxy(mon);
    }

    /// "Your dog steps reluctantly onto a cursed dagger.": the top of the
    /// pile if the hero remembers an object there, else "something".
    // C: dogmove.c dog_move
    fn steps_reluctantly(&mut self, mon: ActorId, at: Coord, events: &mut Vec<GameEvent>) {
        let remembered = self.remembered_glyph(at);
        let object_glyph = match self.level.posed.get(&at) {
            Some(posed) => matches!(posed, Posed::Object { .. }),
            None => {
                remembered.is_some()
                    && remembered != self.trap_glyph(at)
                    && remembered != Some(self.terrain_glyph(at))
            }
        };
        let top = self.arena.items_at_floor(at).first().copied();
        let what = top
            .filter(|_| !self.hallucination() && object_glyph)
            .map(|o| self.distant_name(o, objnam::doname));
        let ptr = self.mdat(mon);
        let verb = Messages::locomotion(
            ptr.map_or(nethacked_i18n::Gait::Walks, gait),
            Messages::step_verb(self.locale),
            self.locale,
        );
        let over = ptr.is_some_and(|d| is_flyer(d) || is_floater(d));
        let view = self.monster_view(mon);
        let line =
            Messages::pet_steps_reluctantly(&view, &verb, over, what.as_deref(), self.locale);
        say(events, &line);
    }

    /// C `finish_meating(mtmp)`: `mon` is done eating; a pet that ate a mimic
    /// and looked like something stops looking like it.
    // C: dogmove.c finish_meating
    pub fn finish_meating(&mut self, mon: ActorId) {
        let mimic = self.mdat(mon).is_some_and(|d| d.glyph == 'm'); // S_MIMIC
        let Some(m) = self.arena.actors.get_mut(mon) else {
            return;
        };
        m.mon.meating = 0;
        if m.mon.m_ap_type != MApType::Nothing && !mimic {
            m.mon.pose(MApType::Nothing, 0);
        }
    }
}
