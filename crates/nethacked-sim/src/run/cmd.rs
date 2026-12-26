//! The commands that walk, run, rush and travel (card R1): C cmd.c `set_move_cmd`,
//! `do_run_<dir>`, `do_rush_<dir>`, `do_rush`, `do_run`, `dotravel`, `dotravel_target`,
//! and the step `rhack` gives a movement command.

use nethacked_core::{ActionAst, RunMode};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, COLNO};

use super::UDir;
use crate::events::GameEvent;
use crate::monmove::flags::nodiag;
use crate::monmove::isok;
use crate::world::{say, SimulationWorld};
use crate::worm::segs::C_DIRS;

/// C `DOMOVE_WALK` (decl.h:313): `domove_attempting` for a step.
pub(crate) const DOMOVE_WALK: i64 = 0x1;
/// C `DOMOVE_RUSH` (decl.h:314): `domove_attempting` for a run, a rush or travel.
pub(crate) const DOMOVE_RUSH: i64 = 0x2;

impl SimulationWorld {
    /// A command that moves the hero: a way (C `do_move_<dir>`), a shifted way (C
    /// `do_run_<dir>`), `g` or `G` and a way (C `do_rush` or `do_run`, then the way; a way
    /// with Ctrl, C `do_rush_<dir>`, is `G`'s), `_` and its goal, and `#retravel`. Its
    /// first step is here, its way in `u`; the steps after it are `domove_turns`.
    // C: cmd.c rhack
    pub(crate) fn move_command(
        &mut self,
        action: ActionAst,
        u: &mut UDir,
        events: &mut Vec<GameEvent>,
    ) {
        let (dir, run) = match action {
            ActionAst::Move(dir) => (dir, 0),
            ActionAst::Run(dir, RunMode::Shift) => (dir, 1),
            ActionAst::Run(dir, mode) => {
                if !self.run_prefix(mode == RunMode::Rush, events) {
                    return;
                }
                (dir, 0)
            }
            ActionAst::Travel(at) => return self.dotravel(at, u, events),
            ActionAst::Retravel => return self.dotravel_target(u, events),
            other => return debug_assert!(false, "{other:?} does not move the hero"),
        };
        if u.menu_requested {
            self.move_ctx.nopick = true; // C set_move_cmd: the `m` prefix
        }
        let code = C_DIRS
            .iter()
            .position(|&d| d == dir)
            .map_or(-1, |i| i as i32);
        let way = self.set_move_cmd(code, run);
        (u.dx, u.dy) = (way.dx, way.dy);
        self.rhack_move(u, events);
    }

    /// C `set_move_cmd(dir, run)`: the way of `dir`, C's `DIR_*` (0 to 7 the compass in
    /// C's order; the stairs' callers give `'<'` and `'>'`, C's `DIR_UP` and `DIR_DOWN`,
    /// for which `u.dz` is set), travel off, and a step on the level begun: a walk, or a
    /// run with `run` (C `context.run`), unless a prefix began one.
    // C: cmd.c set_move_cmd
    pub fn set_move_cmd(&mut self, dir: i32, run: i32) -> UDir {
        let way = usize::try_from(dir)
            .ok()
            .and_then(|d| C_DIRS.get(d))
            .copied();
        let ctx = &mut self.move_ctx;
        (ctx.travel, ctx.travel1) = (false, false);
        if ctx.domove_attempting == 0 && way.is_some() {
            ctx.run = run as u8;
            ctx.domove_attempting |= if run == 0 { DOMOVE_WALK } else { DOMOVE_RUSH };
        }
        way.map_or_else(UDir::default, UDir::of)
    }

    /// C `do_rush` (`rush`, run 2) and `do_run` (`run`, run 3): the prefix of a run;
    /// twice, both are cancelled.
    // C: cmd.c do_rush, do_run
    fn run_prefix(&mut self, rush: bool, events: &mut Vec<GameEvent>) -> bool {
        if self.move_ctx.domove_attempting & DOMOVE_RUSH != 0 {
            self.norep(events, Messages::double_run_prefix(rush, self.locale));
            self.move_ctx.run = 0;
            self.move_ctx.domove_attempting = 0;
            self.reset_cmd_vars(); // C rhack after ECMD_CANCEL
            return false;
        }
        self.move_ctx.run = if rush { 2 } else { 3 };
        self.move_ctx.domove_attempting |= DOMOVE_RUSH;
        true
    }

    /// `rhack`'s movement command: a grid bug's diagonal is refused; a walk steps (and
    /// repeats with a count, C `context.mv`); a run starts its count of `COLNO` moves.
    // C: cmd.c rhack
    fn rhack_move(&mut self, u: &mut UDir, events: &mut Vec<GameEvent>) {
        let attempting = self.move_ctx.domove_attempting;
        if attempting & (DOMOVE_RUSH | DOMOVE_WALK) == 0 {
            return;
        }
        if !self.move_ctx.travel && !self.dxdy_moveok(u) {
            say(events, Messages::cant_get_there(self.locale));
            self.reset_cmd_vars();
            return;
        }
        if attempting & DOMOVE_WALK != 0 {
            if self.moveloop.multi > 0 {
                self.move_ctx.mv = true;
            }
        } else {
            if self.moveloop.multi == 0 {
                self.moveloop.multi = COLNO as u32; // max(COLNO, ROWNO)
            }
            u.last_str_turn = 0;
            self.move_ctx.mv = true;
        }
        self.domove_u(u, events);
    }

    /// C `dxdy_moveok()`: a grid bug has no diagonal way.
    // C: cmd.c dxdy_moveok
    fn dxdy_moveok(&mut self, u: &mut UDir) -> bool {
        if u.dx != 0 && u.dy != 0 && self.youmonst_data().is_some_and(nodiag) {
            (u.dx, u.dy) = (0, 0);
            self.plight.set_udir(0, 0, self.plight.udz.into());
        }
        u.dx != 0 || u.dy != 0
    }

    /// C `reset_cmd_vars(TRUE)`: the command's state cleared.
    // not modelled: the command queue, which the engine does not hold (M8)
    // C: cmd.c reset_cmd_vars
    fn reset_cmd_vars(&mut self) {
        let ctx = &mut self.move_ctx;
        (ctx.run, ctx.nopick, ctx.mv, ctx.domove_attempting) = (0, false, false, 0);
        (ctx.travel, ctx.travel1) = (false, false);
        self.moveloop.multi = 0;
        self.selection_free();
    }

    /// C `dotravel`: "Where do you want to travel to?", and the goal the cursor gave
    /// (`at`) is C's `iflags.travelcc` and `u.tx`, `u.ty`.
    // not modelled: the cursor, `getpos` or `getpos_menu` after the `m` prefix, and its
    // escape: the goal comes with the command, chosen by the frontend's cursor (M8)
    // C: cmd.c dotravel
    fn dotravel(&mut self, at: Coord, u: &mut UDir, events: &mut Vec<GameEvent>) {
        if !u.menu_requested {
            say(events, Messages::travel_prompt(self.locale));
        }
        self.move_ctx.travelcc = (at.x as i16, at.y as i16);
        (self.hero_rooms.tx, self.hero_rooms.ty) = (at.x as i16, at.y as i16);
        self.dotravel_target(u, events);
    }

    /// C `dotravel_target`: travel to `iflags.travelcc` ("No travel destination set." with
    /// none; "You are already here." there), with C's run of travel, 8, and a count of
    /// `COLNO` moves.
    // C: cmd.c dotravel_target
    fn dotravel_target(&mut self, u: &mut UDir, events: &mut Vec<GameEvent>) {
        let (x, y) = self.move_ctx.travelcc;
        let Some(cc) = isok(i32::from(x), i32::from(y)) else {
            say(events, Messages::no_travel_destination(self.locale));
            return self.reset_cmd_vars(); // C rhack after ECMD_OK
        };
        if cc == self.hero_coord() {
            say(events, Messages::already_here(self.locale));
            self.move_ctx.travelcc = (0, 0);
            return self.reset_cmd_vars(); // C rhack after ECMD_OK
        }
        let ctx = &mut self.move_ctx;
        (ctx.travel, ctx.travel1, ctx.run, ctx.nopick) = (true, true, 8, true);
        ctx.domove_attempting |= DOMOVE_RUSH;
        if self.moveloop.multi == 0 {
            self.moveloop.multi = COLNO as u32; // max(COLNO, ROWNO)
        }
        u.last_str_turn = 0;
        self.move_ctx.mv = true;
        self.domove_u(u, events);
    }
}
