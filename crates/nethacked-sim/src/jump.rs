//! The jump: `#jump` and the spell of jumping (C apply.c `jump`,
//! `is_valid_jump_pos`, `check_jump`), and what keeps her from it (do.c
//! `legs_in_no_shape`, steed.c `stucksteed`).
#![allow(clippy::ptr_arg)] // C's `events` vector passes through

use nethacked_core::inventory::EncumbranceTier;
use nethacked_data::items::ItemKindId as K;
use nethacked_data::mondata::{nolimbs, slithy, throws_rocks};
use nethacked_data::props::intrinsic::INTRINSIC;
use nethacked_data::{Prop, WornMask};
use nethacked_i18n::monnam::{monnam, y_monnam_cap};
use nethacked_i18n::{JumpLine, LegWork, Messages, StickyEscape, WoundedLeg};
use nethacked_types::{Coord, DoorState, Tile};

use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::helpless::{MultiReason, NoMoveMsg};
use crate::mtrap::mintrapflags::{FORCETRAP, TOOKPLUNGE};
use crate::mtravel::levels::helpless;
use crate::question::MagicAsk;
use crate::sight::UTrapType;
use crate::spell::cast::Casting;
use crate::spell::SpellKnowledge;
use crate::throw::{closed_door, isok};
use crate::trap::parts::Part;
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// C `enum jump_trajectory`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Trajectory {
    Any,
    Horz,
    Vert,
    Diag,
}

impl Trajectory {
    fn of(dx: i32, dy: i32) -> Self {
        match (dx, dy) {
            (0, 0) => Trajectory::Any,
            (_, 0) => Trajectory::Horz,
            (0, _) => Trajectory::Vert,
            _ => Trajectory::Diag,
        }
    }

    /// Whether an open door that lies `horizontal` stops this way.
    fn stopped_by_door(self, horizontal: bool) -> bool {
        match self {
            Trajectory::Any => false,
            Trajectory::Diag => true,
            way => (way == Trajectory::Horz) == horizontal,
        }
    }
}

/// How a jump came out before its place is asked.
enum Start {
    /// It ends here; whether it took time.
    Ends(bool),
    Goes,
}

impl SimulationWorld {
    /// C `dojump()`, the command: whether it took time.
    // C: apply.c dojump, jump
    pub(crate) fn dojump(&mut self, events: &mut Vec<GameEvent>) -> bool {
        // attempt "jumping" spell if hero has no innate jumping ability
        let known = self.known_spell(K::SPE_JUMPING);
        if !self.jumping() && matches!(known, SpellKnowledge::Fresh | SpellKnowledge::GoingStale) {
            return self.spelleffects(K::SPE_JUMPING, false, false, events) != 0;
        }
        self.jump(0, None, None, events) == Some(true)
    }

    /// C `jump(magic)`, once it is no spell for a command: `magic` is the
    /// skill of the spell, 0 a physical jump; to `aim` if she has said where.
    /// Whether it took time, `None` while she is asked.
    // C: apply.c jump
    pub(crate) fn jump(
        &mut self,
        magic: i32,
        aim: Option<Coord>,
        casting: Option<Casting>,
        events: &mut Vec<GameEvent>,
    ) -> Option<bool> {
        let start = match magic {
            0 => self.cannot_jump(events),
            _ => Start::Goes,
        };
        for check in [Self::jump_held, Self::jump_unfit] {
            if let Start::Ends(took) = start {
                return Some(took);
            }
            if let Start::Ends(took) = check(self, magic, events) {
                return Some(took);
            }
        }
        if let Some(at) = aim {
            return Some(self.jump_to(at, magic, events));
        }
        // not modelled: display_jump_positions and get_valid_jump_position,
        // the squares she may jump to, shown as she looks (M8)
        let prompt = Messages::jump_where(self.locale);
        say(events, prompt);
        let ask = MagicAsk::JumpWhere { magic, casting };
        self.ask_magic(ask, prompt.into(), Vec::new());
        None
    }

    fn jump_says(&self, line: JumpLine, events: &mut Vec<GameEvent>) {
        say(events, Messages::jump_line(line, self.locale));
    }

    /// `jump`'s refusals of a body that cannot jump by itself.
    // C: part of apply.c jump
    fn cannot_jump(&mut self, events: &mut Vec<GameEvent>) -> Start {
        let legless = |d| nolimbs(d) || slithy(d);
        if self.youmonst_data().is_some_and(legless) {
            self.jump_says(JumpLine::NoLegs, events);
        } else if !self.jumping() {
            self.jump_says(JumpLine::NotFar, events);
        } else if !self.stucksteed(false, events) {
            return Start::Goes;
        }
        Start::Ends(false)
    }

    /// `jump`'s refusals of a hero who is held, in water or in the air, in
    /// which the magic takes its time.
    // C: part of apply.c jump
    fn jump_held(&mut self, magic: i32, events: &mut Vec<GameEvent>) -> Start {
        let lines = if self.plight.uswallow {
            (JumpLine::Bounce, JumpLine::Kidding)
        } else if self.plight.uinwater {
            (JumpLine::Swish, JumpLine::Swimming)
        } else if let Some(holder) = self.plight.ustuck {
            let mon = self.arena.actors[holder].clone();
            let who = self.mon_nam(&mon);
            let tame = mon.is_tame && !self.h_or_e(Prop::Conflict) && !mon.mon.mconf;
            let line = if tame {
                self.set_ustuck(None);
                Messages::sticky_escape(StickyEscape::PullFree, &who, self.locale)
            } else if magic != 0 {
                Messages::writhe_in_grasp(&who, self.locale)
            } else {
                Messages::sticky_escape(StickyEscape::Held, &who, self.locale)
            };
            say(events, &line);
            return Start::Ends(tame || magic != 0);
        } else if self.levitation() || self.is_airlevel() || self.is_waterlevel() {
            (JumpLine::Flail, JumpLine::NoTraction)
        } else {
            return Start::Goes;
        };
        let line = if magic != 0 { lines.0 } else { lines.1 };
        self.jump_says(line, events);
        Start::Ends(magic != 0)
    }

    /// `jump`'s refusals of a load, of weakness, of hurt legs and of a steed
    /// in a trap.
    // C: part of apply.c jump
    fn jump_unfit(&mut self, magic: i32, events: &mut Vec<GameEvent>) -> Start {
        let physical = magic == 0;
        let steed = self.usteed();
        if physical && self.hero_encumbrance() > EncumbranceTier::Unencumbered {
            self.jump_says(JumpLine::Loaded, events);
        } else if physical && (self.player_nutrition <= 100 || self.acurr(Attr::Str) < 6) {
            self.jump_says(JumpLine::NoStrength, events);
        } else if physical && self.wounded_legs() {
            self.legs_in_no_shape(LegWork::Jumping, steed.is_some(), events);
        } else if let Some(steed) = steed.filter(|_| self.plight.utrap != 0) {
            let who = monnam(&self.monster_view(steed), self.locale);
            say(
                events,
                &Messages::steed_cannot_jump(&who, true, self.locale),
            );
        } else {
            return Start::Goes;
        }
        Start::Ends(false)
    }

    /// C `check_jump(arg, x, y)`: whether a jump along `traj` passes a square.
    // C: apply.c check_jump
    fn check_jump(&self, traj: Trajectory, x: isize, y: isize) -> bool {
        if self.hero_passes_walls() {
            return true;
        }
        let Some(at) = isok(x, y) else {
            return false;
        };
        let tile = self.level.get_tile(at);
        if tile.is_stwall() || closed_door(tile) {
            return false;
        }
        // empty doorways aren't restricted
        if is_open_door(tile) && traj.stopped_by_door(self.rm_horizontal(at)) {
            return false;
        }
        // let giants jump over boulders
        !self.sobj_at(K::BOULDER, at) || self.youmonst_data().is_some_and(throws_rocks)
    }

    /// C `is_valid_jump_pos(x, y, magic, showmsg)`: why a jump to `at` is
    /// none, if it is none.
    // C: apply.c is_valid_jump_pos
    fn invalid_jump_pos(&mut self, at: Coord, magic: i32) -> Option<JumpLine> {
        let u = self.hero_coord();
        let (dx, dy) = (at.x as i32 - u.x as i32, at.y as i32 - u.y as i32);
        let distu = dx * dx + dy * dy;
        let w = self.uprop(Prop::Jumping);
        let knight = w.intrinsic & !INTRINSIC == 0 && w.extrinsic == 0;
        if magic == 0 && knight && distu != 5 {
            // the Knight jumping restriction still applies when riding
            return Some(JumpLine::IllegalMove);
        } else if distu > if magic != 0 { 6 + magic * 3 } else { 9 } {
            return Some(JumpLine::TooFar);
        } else if isok(at.x as isize, at.y as isize).is_none() {
            return Some(JumpLine::NotThere);
        } else if !self.cansee(at) {
            return Some(JumpLine::LandUnseen);
        }
        let free = magic != 0 || self.hero_passes_walls();
        // flatten out the trajectory => some diagonals re-classified
        let (diag, traj) = if free {
            (Trajectory::Any, Trajectory::Any)
        } else {
            let (ax, ay) = (dx.abs(), dy.abs());
            let flat = match (ax >= 2 * ay, ay >= 2 * ax) {
                (true, _) => (ax, 0),
                (_, true) => (0, ay),
                _ => (ax, ay),
            };
            (Trajectory::of(dx, dy), Trajectory::of(flat.0, flat.1))
        };
        // walk_path doesn't process the starting spot
        let leaves_door = diag == Trajectory::Diag && is_open_door(self.level.get_tile(u));
        if leaves_door && traj.stopped_by_door(self.rm_horizontal(u)) {
            return Some(JumpLine::OutOfDoorway);
        }
        let dest = (at.x as isize, at.y as isize);
        let (clear, _) = self.walk_path(u, dest, |w, x, y| w.check_jump(traj, x, y));
        (!clear).then_some(JumpLine::Obstacle)
    }

    /// `jump` once she has said where: whether it took time.
    // C: part of apply.c jump
    pub(crate) fn jump_to(&mut self, at: Coord, magic: i32, events: &mut Vec<GameEvent>) -> bool {
        if let Some(why) = self.invalid_jump_pos(at, magic) {
            self.jump_says(why, events);
            return false;
        }
        let u = self.hero_coord();
        if let Some(steed) = self.usteed().filter(|_| at == u) {
            let who = y_monnam_cap(&self.monster_view(steed), self.locale);
            say(
                events,
                &Messages::steed_cannot_jump(&who, false, self.locale),
            );
            return false;
        }
        let mut cc = at;
        let wastrapped = self.plight.utrap != 0;
        if wastrapped {
            if self.plight.utraptype == UTrapType::Lava {
                cc = u; // take the branch of her own square below
            }
            if self.jump_out_of_trap(events) {
                return true;
            }
            self.reset_utrap(true, events);
        }
        if cc == u {
            return self.jump_in_place(wastrapped, events);
        }
        let dest = (cc.x as isize, cc.y as isize);
        let mut range = u.chebyshev_distance(cc) as i32;
        let step = |w: &mut Self, x, y| w.hurtle_jump(&mut range, x, y, events);
        let (_, (x, y)) = self.walk_path(u, dest, step);
        if self.ending.game.is_some() {
            return true; // C: done() does not come back
        }
        // hurtle_step moved her there, but the effects of landing are left
        self.teleds_by(isok(x, y).unwrap_or(u), false, events);
        self.nomul_wake(1, false);
        self.moveloop.multi_reason = Some(MultiReason::JumpingAround);
        self.moveloop.nomovemsg = Some(NoMoveMsg::Silent);
        let hunger = self.rnd(25) as i32;
        self.more_hungry(hunger, events);
        true
    }

    /// `jump` out of what holds her feet: whether the jump ends there.
    // C: part of apply.c jump
    fn jump_out_of_trap(&mut self, events: &mut Vec<GameEvent>) -> bool {
        match self.plight.utraptype {
            UTrapType::BearTrap => {
                let left = self.rn2(3) != 0;
                self.jump_says(JumpLine::BearTrap, events);
                let dmg = self.rnd(10) as i32;
                let dmg = maybe_half_phys(dmg, self.half_physical_damage());
                self.losehp(dmg, Killer::by("jumping out of a bear trap"), events);
                if self.ending.game.is_some() {
                    return true;
                }
                let side = [WornMask::W_RINGR, WornMask::W_RINGL][usize::from(left)];
                let timex = 500 + self.rn2(1000);
                self.set_wounded_legs(side, timex, events);
            }
            UTrapType::Pit => self.jump_says(JumpLine::LeapFromPit, events),
            UTrapType::Web => {
                self.jump_says(JumpLine::TearWeb, events);
                self.deltrap(self.hero_coord(), events);
            }
            // not modelled: hliquid, a hallucinated liquid's name (M8)
            UTrapType::Lava => say(events, &Messages::pull_above_lava("lava", self.locale)),
            held @ (UTrapType::BuriedBall | UTrapType::InFloor) => {
                let leg = self.body_part(self.player_id, Part::Leg);
                let ball = held == UTrapType::BuriedBall;
                say(events, &Messages::strain_legs(leg, ball, self.locale));
                for side in [WornMask::W_RINGL, WornMask::W_RINGR] {
                    let timex = 11 + self.rn2(10);
                    self.set_wounded_legs(side, timex, events);
                }
                return true;
            }
            UTrapType::None => {} // C: impossible()
        }
        false
    }

    /// `jump` to the square she is on: whether it took time.
    // C: part of apply.c jump
    fn jump_in_place(&mut self, wastrapped: bool, events: &mut Vec<GameEvent>) -> bool {
        let here = self.hero_coord();
        // escaping from a trap takes precedence over jumping in place
        if wastrapped {
            let hunger = self.rnd(10) as i32;
            self.more_hungry(hunger, events);
            return true;
        }
        if self.trap_at(here).is_some() {
            let flies = self.flying();
            self.jump_says(JumpLine::DownAgain { flies }, events);
            self.dotrap(here, FORCETRAP | TOOKPLUNGE, events);
            return true;
        }
        let hops = self.hallucination();
        self.jump_says(JumpLine::InPlace { hops }, events);
        false
    }

    /// C `legs_in_no_shape(for_what, by_steed)`.
    // C: do.c legs_in_no_shape
    pub(crate) fn legs_in_no_shape(
        &mut self,
        for_what: LegWork,
        by_steed: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let line = match self.usteed().filter(|_| by_steed) {
            Some(steed) => {
                let who = monnam(&self.monster_view(steed), self.locale);
                Messages::steed_in_no_shape(&who, for_what, self.locale)
            }
            None => {
                let leg = self.body_part(self.player_id, Part::Leg);
                Messages::legs_in_no_shape(self.wounded_side(), leg, for_what, self.locale)
            }
        };
        say(events, &line);
    }

    /// C `EWounded_legs & BOTH_SIDES`.
    pub(crate) fn wounded_side(&self) -> WoundedLeg {
        let legs = self.uprop(Prop::WoundedLegs).extrinsic;
        let left = legs & WornMask::W_RINGL.bits() != 0;
        let right = legs & WornMask::W_RINGR.bits() != 0;
        match (left, right) {
            (true, true) => WoundedLeg::Both,
            (true, false) => WoundedLeg::Left,
            (false, true) => WoundedLeg::Right,
            _ => WoundedLeg::Unsided,
        }
    }

    /// C `stucksteed(checkfeeding)`: whether her steed stays where it is.
    // C: steed.c stucksteed
    pub(crate) fn stucksteed(&mut self, checkfeeding: bool, events: &mut Vec<GameEvent>) -> bool {
        let Some(steed) = self.usteed() else {
            return false;
        };
        let Some(rec) = self.arena.actors.get(steed) else {
            return false;
        };
        let stuck = helpless(rec);
        if !(stuck || checkfeeding && rec.mon.meating != 0) {
            return false;
        }
        let who = y_monnam_cap(&self.monster_view(steed), self.locale);
        say(events, &Messages::steed_stays(&who, !stuck, self.locale));
        true
    }
}

/// C `IS_DOOR(typ) && (doormask & D_ISOPEN)`.
fn is_open_door(tile: &Tile) -> bool {
    matches!(
        tile,
        Tile::Door {
            state: DoorState::Open,
            ..
        }
    )
}
