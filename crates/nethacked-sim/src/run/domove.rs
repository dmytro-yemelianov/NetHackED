//! The hero's step (card R1): C hack.c `domove` and the parts of `domove_core` a run
//! adds, and allmain.c `moveloop_core`'s steps that repeat a run.

use nethacked_arena::MApType;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::inventory::EncumbranceTier;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Direction, COLNO};

use super::{UDir, DOMOVE_RUSH, DOMOVE_WALK};
use crate::actions::doors::is_furniture;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::monmove::isok;
use crate::throw::zap_pos;
use crate::travel::{TRAVP_GUESS, TRAVP_TRAVEL};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The hero's step in `dir`, alone (C `u.dx`, `u.dy` from `dir`).
    // C: hack.c domove
    pub fn domove(&mut self, dir: Direction) -> Vec<GameEvent> {
        let mut events = Vec::new();
        self.domove_u(&mut UDir::of(dir), &mut events);
        events
    }

    /// C `domove`: the step the way of `u` (C `domove_core`); a step the command began
    /// that moved her wears the engravings she left and came to (`maybe_smudge_engr`);
    /// then the command's move is done (`domove_attempting`, `kickedloc`).
    // C: hack.c domove
    pub(crate) fn domove_u(&mut self, u: &mut UDir, events: &mut Vec<GameEvent>) {
        let ux1 = self.hero_coord();
        let mut step = Vec::new();
        self.domove_core(u, &mut step);
        self.domove_ends(ux1, u, &mut step);
        events.append(&mut step);
    }

    /// `domove` after `domove_core`, whose events are `step`, from `ux1`. A step that
    /// asks first ends when it is answered.
    // C: hack.c domove
    pub(crate) fn domove_ends(&mut self, ux1: Coord, u: &UDir, step: &mut Vec<GameEvent>) {
        if self.step_asks() {
            self.keep_for_answer(u);
            return;
        }
        let me = self.player_id;
        // C `domove_succeeded`: the step itself moved her (hack.c:2966)
        let moved = step.iter().any(|e| {
            matches!(e, GameEvent::ActorMoved { actor, from, to } if *actor == me && *from == ux1 && to != from)
        });
        if moved && self.move_ctx.domove_attempting & (DOMOVE_RUSH | DOMOVE_WALK) != 0 {
            step.extend(self.maybe_smudge_engr((ux1, self.hero_coord())));
            self.maybe_adjust_hero_bubble(u);
        }
        self.move_ctx.domove_attempting = 0;
        self.kickedloc = None;
    }

    /// C `domove_core`'s start: travel's next step (C `findtravelpath`, or its guess),
    /// then the turbulence of the Planes and a confused or stunned hero's way
    /// (`impaired_movement`), then the step.
    // C: hack.c domove_core
    fn domove_core(&mut self, u: &mut UDir, events: &mut Vec<GameEvent>) {
        if self.move_ctx.travel {
            if !self.findtravelpath(TRAVP_TRAVEL, u, events) {
                let _ = self.findtravelpath(TRAVP_GUESS, u, events);
            }
            self.move_ctx.travel1 = false;
        }
        // C has her way in `u.dx`, `u.dy` itself: travel and `lookaround` turned it
        self.plight.set_udir(u.dx, u.dy, self.plight.udz.into());
        let dir = u.dir();
        if self.too_much_to_move().is_some() {
            events.extend(self.handle_move(dir)); // C carrying_too_much, first
            return;
        }
        if let Some(st) = self.plight.ustuck.filter(|_| self.plight.uswallow) {
            // an engulfed hero's step is at the engulfer, whichever way it goes
            (u.dx, u.dy) = (0, 0);
            self.plight.set_udir(0, 0, self.plight.udz.into());
            let at = self.arena.actors[st].coord;
            self.u_on_newpos(at);
            self.plight.set_u0(at);
            events.extend(self.move_into_actor(st, at, at, NORMAL_SPEED));
            return;
        }
        if self.air_turbulence(events) {
            return self.scheduler.hero_act(NORMAL_SPEED);
        }
        self.slippery_ice_fumbling(events);
        let Some(dir) = self.impaired_movement(dir) else {
            // C nomul(0) after 51 draws, and the turn passes
            return self.scheduler.hero_act(NORMAL_SPEED);
        };
        let last_str_turn = u.last_str_turn;
        *u = UDir {
            last_str_turn,
            ..UDir::of(dir)
        };
        // turbulence may alter where she goes
        let stays = self.water_turbulence(u, events);
        self.plight.set_udir(u.dx, u.dy, self.plight.udz.into());
        if stays || u.dir() == Direction::None {
            // C: travel that found no way steps onto her own square, which takes the move
            return self.scheduler.hero_act(NORMAL_SPEED);
        }
        events.extend(self.handle_move(u.dir()));
    }

    /// `domove_core`'s monster in the way of a runner: one she sees (not as furniture
    /// or an object, unless she is protected from shape changers) or senses, and does
    /// not count safe, stops her; the move takes no time.
    // C: hack.c domove_core
    pub(crate) fn run_stops_at_monster(&mut self, at: Coord) -> bool {
        let Some(mon) = self.m_at(at) else {
            return false;
        };
        if self.move_ctx.run == 0 || self.is_safemon(mon) {
            return false;
        }
        let Some(rec) = self.arena.actors.get(mon) else {
            return false;
        };
        let posing = matches!(rec.mon.m_ap_type, MApType::Furniture | MApType::Object);
        let seen = !self.blind()
            && self.mon_visible(rec)
            && (!posing || self.protection_from_shape_changers());
        if seen || self.sensemon(rec) {
            self.nomul();
            return true;
        }
        false
    }

    /// `domove_core` after the step onto `to`: a runner (not a traveller) stops on a
    /// doorway, in rock or on furniture.
    // C: hack.c domove_core
    pub(crate) fn run_stops_on(&mut self, to: Coord) {
        let run = self.move_ctx.run;
        let tile = self.level.get_tile(to);
        // IS_DOOR || IS_OBSTRUCTED || IS_FURNITURE
        let stops = matches!(tile, nethacked_types::Tile::Door { .. })
            || !zap_pos(tile)
            || is_furniture(tile);
        if run != 0 && run < 8 && stops {
            self.nomul();
        }
    }

    /// C `moveloop_core` after a command that set `context.mv`: while the count or the
    /// run lasts, `lookaround` may stop her (no time then), a count goes down
    /// (`end_running` at its end; a run's `multi` of `COLNO` does not), and she steps.
    // C: allmain.c moveloop_core
    pub(crate) fn domove_turns(&mut self, u: &mut UDir, events: &mut Vec<GameEvent>) {
        while self.moveloop.multi > 0 && self.move_ctx.mv {
            if self.step_asks() {
                break; // the run goes on with the answer
            }
            if !self.hero_in_play() || self.pending.is_some() || self.hero_helpless() {
                // C: a helpless hero's `nomul(-n)` ends the run; the engine's run does not
                // go on after a death or a question either
                self.end_running(true);
                break;
            }
            let start = self.begin_hero_action();
            let mut turn = Vec::new();
            self.lookaround(u, &mut turn);
            if self.moveloop.multi > 0 {
                if self.moveloop.multi < COLNO as u32 {
                    self.moveloop.multi -= 1;
                    if self.moveloop.multi == 0 {
                        self.end_running(true);
                    }
                }
                let at = self.hero_coord();
                self.domove_u(u, &mut turn);
                let still = self.hero_coord() == at && self.scheduler.hero_energy == start.0;
                if still && !self.step_asks() {
                    // the engine's guard: a step that neither moves her nor takes time
                    // ends the run, as each of C's such steps does with `nomul(0)`
                    self.nomul();
                }
                self.hold_time_while_asked(start.0);
                if self.pending.is_none() {
                    self.goto_if_scheduled(&mut turn);
                }
            }
            self.end_hero_action(start, true, &mut turn);
            events.append(&mut turn);
        }
    }
}

impl SimulationWorld {
    /// C `air_turbulence()`: whether the Plane of Air keeps the hero from moving.
    // C: hack.c air_turbulence
    pub(super) fn air_turbulence(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if !self.is_airlevel() || self.rn2(4) == 0 || self.levitation() || self.flying() {
            return false;
        }
        let case = self.rn2(3);
        say(events, Messages::air_turbulence(case, self.locale));
        if case != 1 {
            self.exercise(Attr::Dex, case == 2, events);
        }
        true
    }

    /// C `water_turbulence()`: under water the step `u` may go another way; whether the move
    /// ends here, for a hero who goes nowhere or carries too much to climb out.
    // C: hack.c water_turbulence
    pub(super) fn water_turbulence(&mut self, u: &mut UDir, events: &mut Vec<GameEvent>) -> bool {
        if !self.plight.uinwater {
            return false;
        }
        self.water_friction(u, events);
        if u.dx == 0 && u.dy == 0 {
            self.nomul();
            return true;
        }
        let wtmod = match self.swimming() {
            true => EncumbranceTier::Stressed,  // MOD_ENCUMBER
            false => EncumbranceTier::Burdened, // SLT_ENCUMBER
        };
        let here = self.hero_coord();
        let climbs = isok(here.x as i32 + u.dx, here.y as i32 + u.dy)
            .is_some_and(|to| !self.is_pool(to) && !self.is_waterlevel());
        if climbs && self.hero_encumbrance() > wtmod {
            say(events, Messages::too_much_to_climb_out(self.locale));
            self.nomul();
            return true;
        }
        false
    }

    /// C `water_friction()`: natural turbulence turns the step `u` of a hero under water.
    // C: hack.c water_friction
    fn water_friction(&mut self, u: &mut UDir, events: &mut Vec<GameEvent>) {
        if self.swimming() && self.rn2(4) != 0 {
            return; // natural swimmers have an advantage
        }
        if u.dx != 0 && self.rn2(if u.dy == 0 { 3 } else { 6 }) == 0 {
            // 1/3 chance or half that
            (u.dx, u.dy) = (0, self.drifts(|d| (0, d)));
        } else if u.dy != 0 && self.rn2(if u.dx == 0 { 3 } else { 5 }) == 0 {
            // 1/3 or 1/5, not 1/6, for the odds of the one above count in
            (u.dx, u.dy) = (self.drifts(|d| (d, 0)), 0);
        } else {
            return;
        }
        say(events, Messages::water_turbulence(self.locale));
    }

    /// `water_friction`'s new way along one axis: none, or one that stays in the water.
    // C: hack.c water_friction
    fn drifts(&mut self, way: impl Fn(i32) -> (i32, i32)) -> i32 {
        let here = self.hero_coord();
        loop {
            let d = self.rn2(3) as i32 - 1;
            let (dx, dy) = way(d);
            let to = isok(here.x as i32 + dx, here.y as i32 + dy);
            if d == 0 || to.is_some_and(|c| self.is_pool(c)) {
                return d;
            }
        }
    }
}
