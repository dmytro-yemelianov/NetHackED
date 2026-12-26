//! The steps of C `domove_core` before the hero reaches the square: an
//! impaired hero's random way, the edge of the map and a holder's grip.

use nethacked_data::{MonsterSpeciesId, Prop};
use nethacked_i18n::{monnam, Messages, StickyEscape};
use nethacked_types::{Coord, Direction};

use crate::events::GameEvent;
use crate::mdeath::sticks;
use crate::world::{say, SimulationWorld};

/// C `dirs_ord[]` (decl.c:81): the four orthogonal ways first.
pub(crate) const DIRS_ORD: [Direction; 8] = [
    Direction::West,
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::NorthWest,
    Direction::NorthEast,
    Direction::SouthEast,
    Direction::SouthWest,
];

impl SimulationWorld {
    /// C `impaired_movement`: a stunned or confused hero (`u_maybe_impaired`)
    /// steps a way `confdir` draws, drawn again while it leads off the map
    /// or into rock. `None` after the 51st draw: she stays (C `nomul(0)`,
    /// and the turn passes).
    // C: hack.c impaired_movement
    pub(crate) fn impaired_movement(&mut self, dir: Direction) -> Option<Direction> {
        if !self.hero_moves_at_random() {
            return Some(dir);
        }
        let at = self.hero_coord();
        let mut tries = 0;
        loop {
            tries += 1;
            if tries > 51 {
                self.nomul();
                return None;
            }
            let dir = self.confdir();
            let (dx, dy) = dir.delta();
            let to = crate::monmove::isok(at.x as i32 + dx as i32, at.y as i32 + dy as i32);
            let rock = |w: &Self, c| w.youmonst_data().is_some_and(|d| w.bad_rock(d, c));
            if to.is_some_and(|c| !rock(self, c)) {
                return Some(dir);
            }
        }
    }

    /// C `confdir(TRUE)`: a random way, orthogonal for a grid bug, which is
    /// `u.dx`, `u.dy` from now on.
    // C: cmd.c confdir
    pub(crate) fn confdir(&mut self) -> Direction {
        let grid_bug = self.youmonst_data().and_then(|d| d.id) == Some(MonsterSpeciesId::GRID_BUG);
        let kmax = if grid_bug { 4 } else { 8 };
        let dir = DIRS_ORD[self.rn2(kmax) as usize];
        let (dx, dy) = dir.delta();
        self.plight
            .set_udir(dx as i32, dy as i32, self.plight.udz.into());
        dir
    }

    /// C `move_out_of_bounds(x, y)`: the step leaves the map. The `F`
    /// prefix fights the edge instead (`handle_melee_attack`).
    // not modelled: the option `mention_walls`, off, and its line (M8)
    // C: hack.c move_out_of_bounds
    pub(super) fn move_out_of_bounds(&mut self) -> Vec<GameEvent> {
        self.nomul();
        Vec::new() // C context.move = 0: no time passes
    }

    /// C `escape_from_sticky_mon(x, y)`: a hero held by `u.ustuck` steps
    /// away from it. A sticking hero lets go; else she pulls free, or the
    /// holder keeps her and the turn is lost (true).
    // C: hack.c escape_from_sticky_mon
    pub(crate) fn escape_from_sticky_mon(
        &mut self,
        to: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(st) = self.plight.ustuck.filter(|_| !self.plight.uswallow) else {
            return false;
        };
        if self.arena.actors[st].coord == to {
            return false;
        }
        let name = |w: &Self| monnam::y_monnam(&w.monster_view(st), w.locale);
        if !self.m_next2u(st) {
            self.set_ustuck(None); // perhaps it fled
            return false;
        } else if self.youmonst_data().is_some_and(sticks) {
            self.set_ustuck(None);
            let line = Messages::sticky_escape(StickyEscape::Release, &name(self), self.locale);
            say(events, &line);
            return false;
        }
        // asleep or paralyzed: 37.5% to get away, 12.5% to wake it
        let held = !self.arena.actors[st].mon.mcanmove;
        let roll = self.rn2(if held { 8 } else { 40 });
        if roll == 3 && held {
            let m = &mut self.arena.actors[st].mon;
            (m.mfrozen, m.msleeping) = (1, false); // free to move next turn
        }
        let a = &self.arena.actors[st];
        let keeps = a.mon.mconf || !a.is_tame || self.h_or_e(Prop::Conflict);
        if roll > 2 && keeps {
            let line = Messages::sticky_escape(StickyEscape::Held, &name(self), self.locale);
            say(events, &line);
            self.nomul();
            return true;
        }
        let line = Messages::sticky_escape(StickyEscape::PullFree, &name(self), self.locale);
        self.set_ustuck(None);
        say(events, &line);
        false
    }
}
