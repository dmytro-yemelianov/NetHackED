//! The hero or a monster thrown through the air (C dothrow.c `hurtle`,
//! `hurtle_step`, `will_hurtle`, `mhurtle`, `mhurtle_step`, `walk_path`).
#![allow(clippy::ptr_arg)] // C's `events` vector passes through

use nethacked_arena::ActorId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::mondata::{bigmonst, touch_petrifies};
use nethacked_data::props::intrinsic::I_SPECIAL;
use nethacked_data::{MonsterSize, Prop, WornMask};
use nethacked_i18n::grammar::an;
use nethacked_i18n::monnam::{a_monnam, x_monnam, Article, AUGMENT_IT, EXACT_NAME};
use nethacked_i18n::monnam::{SUPPRESS_NAME, SUPPRESS_SADDLE};
use nethacked_i18n::{LiquidLine, Messages, MonGender, Sense};
use nethacked_types::{Coord, DoorState, Tile};

use super::flight::{closed_door, isok, zap_pos};
use crate::end::Killer;
use crate::events::GameEvent;
use crate::helpless::{MultiReason, NoMoveMsg};
use crate::mon_types::{MTrap, MmFlags};
use crate::monmove::carry::WT_TOOMUCH_DIAGONAL;
use crate::monmove::flags::nodiag;
use crate::mtrap::mintrapflags::{FORCEBUNGLE, HURTLING};
use crate::uhitm::Shown;
use crate::world::{maybe_half_phys, say, SimulationWorld};

impl SimulationWorld {
    /// C `walk_path(src_cc, dest_cc, check_proc, arg)`: the squares of the
    /// line from `src` to `dest`, each given to `check` until it says stop.
    /// Returns whether the whole path was walked, and the last good square,
    /// C's `dest_cc` after the call.
    // C: dothrow.c walk_path
    pub(crate) fn walk_path(
        &mut self,
        src: Coord,
        dest: (isize, isize),
        mut check: impl FnMut(&mut Self, isize, isize) -> bool,
    ) -> (bool, (isize, isize)) {
        let (mut x, mut y) = (src.x as isize, src.y as isize);
        let (dx, dy) = ((dest.0 - x).abs(), (dest.1 - y).abs());
        let x_change = if dest.0 < x { -1 } else { 1 };
        let y_change = if dest.1 < y { -1 } else { 1 };
        let mut err = 0;
        for _ in 0..dx.max(dy) {
            let prev = (x, y);
            if dx < dy {
                y += y_change;
                err += dx << 1;
                if err > dy {
                    x += x_change;
                    err -= dy << 1;
                }
            } else {
                x += x_change;
                err += dy << 1;
                if err > dx {
                    y += y_change;
                    err -= dx << 1;
                }
            }
            if !check(self, x, y) {
                return (false, prev);
            }
        }
        (true, dest)
    }

    /// C `hurtle(dx, dy, range, verbose)`: the hero moves through the air
    /// for a few squares, helpless the while.
    // C: dothrow.c hurtle
    pub fn hurtle(
        &mut self,
        dx: i32,
        dy: i32,
        range: i32,
        verbose: bool,
        events: &mut Vec<GameEvent>,
    ) {
        // assume that there is no slack in the chain
        if self.ball_on_floor().is_some() {
            let feel = Messages::you_sense(Sense::Feel, self.unaware(), false, self.locale);
            say(events, &Messages::ball_tug(feel, self.locale));
            self.nomul();
            return;
        }
        if self.anchored_by_trap(events) {
            return;
        }
        // make sure dx and dy are [-1,0,1]
        let (dx, dy) = (dx.signum(), dy.signum());
        if range == 0 || (dx == 0 && dy == 0) || self.plight.ustuck.is_some() {
            return; // paranoia
        }
        self.nomul_wake(range.max(0) as u32, false);
        self.moveloop.multi_reason = Some(MultiReason::MovingThroughTheAir);
        self.moveloop.nomovemsg = Some(NoMoveMsg::Silent); // it just happens
        if verbose {
            say(events, Messages::hurtle_away(range > 1, self.locale));
        }
        // if we're in the midst of shooting multiple projectiles, stop
        self.endmultishot_mon(true, events);
        let uc = self.hero_coord();
        let cc = (
            uc.x as isize + (dx * range) as isize,
            uc.y as isize + (dy * range) as isize,
        );
        let mut range = range;
        self.walk_path(uc, cc, |w, x, y| w.hurtle_step(&mut range, x, y, events));
    }

    /// C `endmultishot(verbose)` of the volley in `gm.m_shot`.
    // C: dothrow.c endmultishot
    fn endmultishot_mon(&mut self, verbose: bool, events: &mut Vec<GameEvent>) {
        let shot = self.attack.m_shot;
        if shot.i < shot.n {
            if verbose && !self.attack.mon_moving {
                let line = Messages::stop_volley(shot.s, shot.i as u32, self.locale);
                say(events, &line);
            }
            self.attack.m_shot.n = shot.i; // make current shot be the last
        }
    }

    /// C `hurtle_step(arg, x, y)`: one square of the hero's flight.
    // C: dothrow.c hurtle_step
    fn hurtle_step(
        &mut self,
        range: &mut i32,
        x: isize,
        y: isize,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(at) = isok(x, y) else {
            say(events, Messages::spirits_hold_back(self.locale));
            return false;
        };
        if !self.in_out_region(at, events) || *range == 0 {
            return false; // previous step wants to stop now
        }
        let via_jumping = self.uprop(Prop::Wwalking).extrinsic & I_SPECIAL != 0;
        let stopping_short = via_jumping && *range < 2;
        if let Some(why) = self.hurtle_obstacle(at, events) {
            let dmg = self.rnd((2 + *range) as u32) as i32;
            let dmg = maybe_half_phys(dmg, self.half_physical_damage());
            self.losehp(dmg, Killer::by(why), events);
            self.wake_nearto(at, 10, events);
            return false;
        }
        if let Some(mon) = self.m_at(at) {
            self.hurtle_bump(mon, at, events);
            return false;
        }
        let u = self.hero_coord();
        if u.x != at.x && u.y != at.y && self.hero_squeezes(u, at) && self.sokoban_rules() {
            // Move at a diagonal.
            say(events, Messages::abrupt_halt(self.locale));
            return false;
        }
        // C puts the ball and the chain down before she moves
        let Some(dragged) = self.drag_along(at, events) else {
            return false;
        };
        self.put_bc_back(dragged, events);
        self.u_on_newpos(at);
        self.place_steed_with_hero();
        self.earth_sense(events);
        self.vision_recalc();
        if self.level.get_tile(u) != self.level.get_tile(at) {
            self.switch_terrain(events);
        }
        // might be entering a special room, or leaving shop with unpaid goods
        events.extend(self.check_special_room(false, u, at));
        if self.hurtles_over_liquid(at, stopping_short, events) {
            return false;
        }
        if !stopping_short {
            if let Some(ret) = self.hurtle_trap(at, range, via_jumping, events) {
                return ret;
            }
        }
        *range = (*range - 1).max(0); // make sure our range never goes negative
        true
    }

    /// C `hurtle_jump(arg, x, y)`: one square of the hero's jump. The last
    /// one is not flown over: the caller of `walk_path` lands her there.
    // C: dothrow.c hurtle_jump
    pub(crate) fn hurtle_jump(
        &mut self,
        range: &mut i32,
        x: isize,
        y: isize,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let save_ewwalking = self.uprop(Prop::Wwalking).extrinsic;
        // prevent jumping over water from being placed in that water
        self.hero_props.get_mut(Prop::Wwalking).extrinsic |= I_SPECIAL;
        let res = self.hurtle_step(range, x, y, events);
        self.hero_props.get_mut(Prop::Wwalking).extrinsic = save_ewwalking;
        res
    }

    /// Whether the hero's diagonal step `u` -> `at` goes between two rocks
    /// (C `bad_rock` at both corners).
    fn hero_squeezes(&self, u: Coord, at: Coord) -> bool {
        let Some(you) = self.youmonst_data() else {
            return false;
        };
        let (c1, c2) = (
            Coord::new_unchecked(u.x, at.y),
            Coord::new_unchecked(at.x, u.y),
        );
        self.bad_rock(you, c1) && self.bad_rock(you, c2)
    }

    /// What stops the hero's flight at `at`, with its lines (C
    /// `hurtle_step`'s `why`): the killer's text of the bump.
    // C: dothrow.c hurtle_step
    fn hurtle_obstacle(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> Option<&'static str> {
        let pw = self.uprop(Prop::PassesWalls);
        let may_pass = self.may_passwall(at);
        if (pw.intrinsic != 0 || pw.extrinsic != 0) && may_pass {
            return None;
        }
        let u = self.hero_coord();
        let tile = self.level.get_tile(at).clone();
        let diagonal = u.x != at.x && u.y != at.y;
        let open_door = matches!(
            tile,
            Tile::Door {
                state: DoorState::Open,
                ..
            }
        );
        let odoor_diag = open_door && diagonal;
        if !zap_pos(&tile) || closed_door(&tile) || odoor_diag {
            // C IS_TREE (rm.h)
            let tree = self.is_tree(at);
            let why = match (!zap_pos(&tile), odoor_diag) {
                (true, _) if tree => "bumping into a tree",
                (true, _) => "bumping into a wall",
                (false, true) => "bumping into a door frame",
                (false, false) => "bumping into a closed door",
            };
            if odoor_diag {
                say(events, Messages::hit_door_frame(self.locale));
            }
            say(events, Messages::ouch(self.locale));
            return Some(why);
        }
        if tile == Tile::IronBars {
            say(events, LiquidLine::CrashIntoBars.text(self.locale));
            return Some("crashing into iron bars");
        }
        if let Some(boulder) = self.floor_boulder_at(at) {
            let name = self.xname_observe(boulder);
            say(events, &Messages::bump_into_boulder(&name, self.locale));
            return Some("bumping into a boulder");
        }
        if !may_pass {
            say(events, Messages::smack_into_something(self.locale));
            return Some("touching the edge of the universe");
        }
        if diagonal && self.hero_squeezes(u, at) {
            let pack = self.inv_weight() + i64::from(self.hero_weight_capacity());
            let too_much = pack > WT_TOOMUCH_DIAGONAL;
            if self.youmonst_data().is_some_and(bigmonst) || too_much {
                say(events, Messages::wedged_in_crevice(too_much, self.locale));
                return Some("wedging into a narrow crevice");
            }
        }
        None
    }

    /// The hero's flight ends against `mon` (C `hurtle_step`).
    // C: dothrow.c hurtle_step
    fn hurtle_bump(&mut self, mon: ActorId, at: Coord, events: &mut Vec<GameEvent>) {
        let glyph = self.glyph_at(at);
        self.arena.actors[mon].mon.mundetected = false; // wakeup() will handle mimic
        let view = self.augmented_view(mon);
        let named = self.arena.actors[mon].mon.mgivenname.is_some();
        let suppress = if named { SUPPRESS_SADDLE } else { 0 } | AUGMENT_IT;
        let mnam = x_monnam(&view, Article::A, None, suppress, false, self.locale);
        let found =
            (!matches!(glyph, Shown::Monster(_) | Shown::Invisible)).then(|| self.noit_gender(mon));
        say(events, &Messages::bump_into_mon(&mnam, found, self.locale));
        self.wakeup(mon, false, events);
        if !self.canspotmon(&self.arena.actors[mon]) {
            self.map_invisible(at);
        }
        self.setmangry(mon, false, events);
        let data = self.mdat(mon).cloned();
        // this is a bodily collision, so check for body armor
        if data.as_ref().is_some_and(touch_petrifies) && !self.hero_body_armored() {
            let name = data.as_ref().map_or(String::new(), |d| an(&d.name));
            self.instapetrify(&format!("bumping into {name}"), events);
        }
        let bare = self.which_armor(mon, WornMask::W_ARMU | WornMask::W_ARM | WornMask::W_ARMC);
        if self.youmonst_data().is_some_and(touch_petrifies) && bare.is_none() {
            self.minstapetrify(mon, true, events);
        }
        self.wake_nearto(at, 10, events);
    }

    /// C `pronoun_gender(mtmp, PRONOUN_NO_IT)`, which picks `noit_mhim`.
    // C: mondata.c pronoun_gender
    fn noit_gender(&self, mon: ActorId) -> MonGender {
        let m = &self.arena.actors[mon];
        let person = self.mdat(mon).is_some_and(|d| {
            use nethacked_data::mondata::{humanoid, is_neuter, type_is_pname};
            !is_neuter(d) && (humanoid(d) || d.is_unique || type_is_pname(d))
        });
        match (person, m.sex) {
            (false, _) => MonGender::Neuter,
            (true, Some(nethacked_arena::ActorSex::Female)) => MonGender::Female,
            (true, _) => MonGender::Male,
        }
    }

    /// C `uarmu || uarm || uarmc`.
    /// C `mhurtle_step`: `mon` turns to stone by touching `other` without a
    /// shirt, suit or cloak on.
    // C: dothrow.c mhurtle_step
    fn touch_stones(
        &mut self,
        mon: ActorId,
        other: ActorId,
        byplayer: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let bare = self.which_armor(mon, WornMask::W_ARMU | WornMask::W_ARM | WornMask::W_ARMC);
        if self.mdat(other).is_some_and(touch_petrifies) && bare.is_none() {
            self.minstapetrify(mon, byplayer, events);
        }
    }

    fn hero_body_armored(&self) -> bool {
        [ArmorSlot::Shirt, ArmorSlot::Suit, ArmorSlot::Cloak]
            .into_iter()
            .any(|slot| self.worn_in(slot).is_some())
    }

    /// C `will_hurtle(mon, x, y)`: whether `mon` (the hero too) would be
    /// moved to `at` by a push.
    // C: dothrow.c will_hurtle
    pub(crate) fn will_hurtle(&mut self, mon: ActorId, at: Option<Coord>) -> bool {
        let Some(at) = at else {
            return false;
        };
        let flags = MmFlags::IGNOREWATER | MmFlags::IGNORELAVA;
        if mon == self.player_id {
            // C goodpos() with &youmonst
            let you = self.youmonst_data().cloned();
            if you.as_ref().is_some_and(|d| d.size >= MonsterSize::Huge) {
                return false;
            }
            return self.goodpos(at, you.as_ref(), flags);
        }
        if self.mhurtle_stuck(mon) {
            return false;
        }
        self.goodpos_mon(at, mon, flags)
    }

    /// C `mon->data->msize >= MZ_HUGE || mon == u.ustuck || mon->mtrapped`.
    fn mhurtle_stuck(&self, mon: ActorId) -> bool {
        let huge = self.mdat(mon).is_some_and(|d| d.size >= MonsterSize::Huge);
        huge || self.plight.ustuck == Some(mon) || self.arena.actors[mon].mon.mtrapped
    }

    /// C `mhurtle(mon, dx, dy, range)`: a monster moves through the air for
    /// a few squares.
    // C: dothrow.c mhurtle
    pub fn mhurtle(
        &mut self,
        mon: ActorId,
        dx: i32,
        dy: i32,
        range: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let mon_moving = self.attack.mon_moving;
        self.wakeup(mon, !mon_moving, events);
        // At the very least, debilitate the monster
        self.arena.actors[mon].movement = 0;
        self.arena.actors[mon].mon.mstun = true;
        // Is the monster stuck or too heavy to push?
        if self.mhurtle_stuck(mon) {
            if self.canseemon(&self.arena.actors[mon]) {
                let view = self.monster_view(mon);
                say(events, &Messages::mon_wont_budge(&view, self.locale));
            }
            return;
        }
        let (dx, dy) = (dx.signum(), dy.signum());
        if range == 0 || (dx == 0 && dy == 0) {
            return; // paranoia
        }
        // don't let grid bugs be hurtled diagonally
        if dx != 0 && dy != 0 && self.mdat(mon).is_some_and(nodiag) {
            return;
        }
        // undetected monster can be moved by your strike
        self.arena.actors[mon].mon.mundetected = false;
        if self.arena.actors[mon].mon.m_ap_type != nethacked_arena::MApType::Nothing {
            self.seemimic(mon, events);
        }
        let mc = self.arena.actors[mon].coord;
        let end = |from, d: i32| from as isize + (d * range) as isize;
        let cc = (end(mc.x, dx), end(mc.y, dy));
        self.walk_path(mc, cc, |w, x, y| w.mhurtle_step(mon, x, y, events));
        // a trap on the way may have taken it off the level
        let landed = self.arena.actors.get(mon).filter(|m| !m.is_dead);
        if let Some(at) = landed.map(|m| m.coord) {
            if self.trap_at(at).is_some() {
                self.mintrap(mon, FORCEBUNGLE, events);
            } else {
                self.minliquid(mon, mon_moving, events);
            }
        }
    }

    /// C `mhurtle_step(arg, x, y)`: one square of a monster's flight.
    // C: dothrow.c mhurtle_step
    fn mhurtle_step(
        &mut self,
        mon: ActorId,
        x: isize,
        y: isize,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(at) = isok(x, y) else {
            return false;
        };
        if self.will_hurtle(mon, Some(at)) && self.m_in_out_region(mon, at, events) {
            if !self.is_usteed(mon) {
                self.arena.actors[mon].coord = at;
            } else {
                // steed is hurtling, move hero which will also move steed
                self.plight.set_u0(self.hero_coord());
                self.u_on_newpos(at);
                self.place_steed_with_hero();
                self.vision_recalc();
            }
            self.set_apparxy(mon);
            if self.level.get_tile(at).is_waterwall() {
                return false;
            }
            let res = self.mintrap(mon, HURTLING, events);
            return !matches!(res, MTrap::Killed | MTrap::Caught | MTrap::Moved);
        }
        if let Some(mtmp) = self.m_at(at).filter(|m| *m != mon) {
            let (a, b) = (&self.arena.actors[mon], &self.arena.actors[mtmp]);
            if self.canseemon(a) || self.canseemon(b) {
                let other = a_monnam(&self.monster_view(mtmp), self.locale);
                let line = Messages::mon_bumps_into(&self.monster_view(mon), &other, self.locale);
                say(events, &line);
            }
            self.wakeup(mtmp, !self.attack.mon_moving, events);
            // check whether 'mon' is turned to stone by touching 'mtmp', and
            // whether 'mtmp' is by being touched by 'mon'
            self.touch_stones(mon, mtmp, !self.attack.mon_moving, events);
            self.touch_stones(mtmp, mon, !self.attack.mon_moving, events);
        } else if at == self.hero_coord() {
            self.mhurtle_into_hero(mon, events);
        }
        false
    }

    /// A monster has caused `mon` to hurtle against the hero (C
    /// `mhurtle_step`).
    // C: dothrow.c mhurtle_step
    fn mhurtle_into_hero(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let view = self.augmented_view(mon); // Some_Monnam
        say(events, &Messages::mon_bumps_into_you(&view, self.locale));
        self.stop_occupation(events);
        // check whether 'mon' is turned to stone by touching poly'd hero
        let bare = self.which_armor(mon, WornMask::W_ARMU | WornMask::W_ARM | WornMask::W_ARMC);
        if self.hero_touch_petrifies() && bare.is_none() {
            // give poly'd hero credit/blame despite a monster causing it
            self.minstapetrify(mon, true, events);
        }
        let stony = self.mdat(mon).is_some_and(touch_petrifies);
        if stony && !self.hero_body_armored() {
            // "{your,a} hurtling cockatrice" w/o assigned name
            let tame = self.arena.actors[mon].is_tame;
            let article = if tame { Article::Your } else { Article::A };
            let suppress = EXACT_NAME | SUPPRESS_NAME;
            let who = x_monnam(
                &view,
                article,
                Some("hurtling"),
                suppress,
                false,
                self.locale,
            );
            self.instapetrify(&format!("being hit by {who}"), events);
        }
    }
}
