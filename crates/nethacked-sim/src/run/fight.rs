//! The `F` command: `domove_core` with `context.forcefight`, a step that attacks its square
//! whatever is there and never goes to it.

use nethacked_core::energy::NORMAL_SPEED;
use nethacked_i18n::{Futile, Messages};
use nethacked_types::{Coord, Direction};

use super::UDir;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};
use crate::worm::segs::C_DIRS;

impl SimulationWorld {
    /// `F` at the square `at` next to the hero. What keeps her from a step keeps her from
    /// this too: her load, turbulence, ice, a holder; confused, she strikes a random way;
    /// engulfed, the engulfer. Off the map no `Coord` names a square: her own stands for it
    /// where she is at the edge.
    // C: hack.c domove_core
    pub(crate) fn handle_melee_attack(&mut self, at: Coord) -> Vec<GameEvent> {
        let here = self.hero_coord();
        let toward = |d: &Direction| here.step(*d).unwrap_or(here) == at;
        let dir = C_DIRS.iter().copied().find(toward);
        if dir.is_none() && !self.plight.uswallow {
            return Vec::new();
        }
        if let Some(events) = self.carrying_too_much() {
            return events;
        }
        let mut events = Vec::new();
        let cost = self.hero_move_cost();
        if let Some(st) = self.plight.ustuck.filter(|_| self.plight.uswallow) {
            let at = self.arena.actors[st].coord;
            self.u_on_newpos(at);
            self.plight.set_u0(at);
            self.nomul();
            self.do_attack((st, at), true, &mut events);
            self.scheduler.hero_act(cost);
            return events;
        }
        if self.air_turbulence(&mut events) {
            self.scheduler.hero_act(cost);
            return events;
        }
        self.slippery_ice_fumbling(&mut events);
        let Some(dir) = dir.and_then(|d| self.impaired_movement(d)) else {
            self.scheduler.hero_act(NORMAL_SPEED);
            return events;
        };
        let mut u = UDir::of(dir);
        if !self.water_turbulence(&mut u, &mut events) {
            self.fight_toward(u.dir(), &mut events);
        }
        self.scheduler.hero_act(cost);
        events
    }

    /// The rest of `domove_core` for `F`: the monster there, bars, a web, or nothing. A
    /// leprechaun that dodged has left thin air.
    // C: hack.c domove_core, move_out_of_bounds
    fn fight_toward(&mut self, dir: Direction, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        let (dx, dy) = dir.delta();
        let to = (here.x as i32 + dx as i32, here.y as i32 + dy as i32);
        let Some(at) = crate::monmove::isok(to.0, to.1) else {
            say(
                events,
                &Messages::attack_empty(Futile::Unknown, self.locale),
            );
            return self.nomul();
        };
        if self.escape_from_sticky_mon(at, events) {
            return;
        }
        self.plight.set_u0(here); // C hack.c:2780
        if let Some(target) = self.m_at(at) {
            self.nomul();
            if self.do_attack((target, at), true, events) {
                return;
            }
        }
        if !self.domove_fight_ironbars(at, events) && !self.domove_fight_web(at, events) {
            self.domove_fight_empty(at, true, events);
        }
    }
}
