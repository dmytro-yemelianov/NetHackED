//! The hero's step (card R1): C hack.c `domove` and the parts of `domove_core` a run
//! adds, and allmain.c `moveloop_core`'s steps that repeat a run.

use nethacked_arena::MApType;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_types::{Coord, Direction, COLNO};

use super::{UDir, DOMOVE_RUSH, DOMOVE_WALK};
use crate::actions::doors::is_furniture;
use crate::events::GameEvent;
use crate::throw::zap_pos;
use crate::travel::{TRAVP_GUESS, TRAVP_TRAVEL};
use crate::world::SimulationWorld;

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
    // not modelled: the hero's air bubble on the Plane of Water,
    // `maybe_adjust_hero_bubble` (M6c)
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
        }
        self.move_ctx.domove_attempting = 0;
        self.kickedloc = None;
    }

    /// C `domove_core`'s start: travel's next step (C `findtravelpath`, or its guess),
    /// then a confused or stunned hero's way (`impaired_movement`), then the step.
    // not modelled: `air_turbulence` and `water_turbulence` of the Planes (M6c)
    // C: hack.c domove_core
    fn domove_core(&mut self, u: &mut UDir, events: &mut Vec<GameEvent>) {
        if self.move_ctx.travel {
            if !self.findtravelpath(TRAVP_TRAVEL, u, events) {
                let _ = self.findtravelpath(TRAVP_GUESS, u, events);
            }
            self.move_ctx.travel1 = false;
        }
        let dir = u.dir();
        if self.too_much_to_move().is_some() || self.plight.uswallow {
            // C carrying_too_much, first; an engulfed hero's step is at the engulfer
            events.extend(self.handle_move(dir));
            return;
        }
        self.slippery_ice_fumbling(events);
        match self.impaired_movement(dir) {
            // C: travel that found no way steps onto her own square, which takes the move
            Some(Direction::None) => self.scheduler.hero_act(self.hero_move_cost()),
            Some(d) => {
                let last_str_turn = u.last_str_turn;
                *u = UDir {
                    last_str_turn,
                    ..UDir::of(d)
                };
                events.extend(self.handle_move(d));
            }
            // C nomul(0) after 51 draws, and the turn passes
            None => self.scheduler.hero_act(NORMAL_SPEED),
        }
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
    /// Whether the Plane of Air keeps the hero from moving.
    // not ported: air_turbulence (W1)
    // C: hack.c air_turbulence
    #[allow(dead_code)] // no caller until the port of its C caller
    pub(crate) fn air_turbulence(&mut self, events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("air_turbulence");
        let _ = events;
        false
    }

    /// Water may turn the step `u` and its goal `to`; whether the move ends here.
    // not ported: water_turbulence (W1)
    // C: hack.c water_turbulence
    #[allow(dead_code)] // no caller until the port of its C caller
    pub(crate) fn water_turbulence(
        &mut self,
        u: &mut UDir,
        to: &mut (i32, i32),
        events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("water_turbulence");
        let _ = (u, to, events);
        false
    }
}
