//! What stands in the way of the hero's step in C `test_move` (hack.c): a
//! boulder, rock, a wall, iron bars or a closed door.

use nethacked_data::Prop;
use nethacked_i18n::Messages;
use nethacked_types::{BranchId, Coord, DoorState, Tile};

use crate::events::GameEvent;
use crate::monmove::flags::passes_bars;
use crate::question::PendingQuestion;
use crate::world::{say, SimulationWorld};
use crate::Attr;

impl SimulationWorld {
    /// `test_move`'s boulder (hack.c:1217): a runner who sees it stops unless
    /// she could move onto it, any other pushes it ([`Self::moverock`]).
    /// Whether she goes on.
    // not modelled: a hero who tunnels without a pick, `still_chewing` (M7);
    // the message of `mention_walls`, off (M8)
    // C: hack.c test_move
    pub(super) fn passes_boulder(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let free = self.passes_walls() && !self.sokoban_rules();
        if free || self.floor_boulder_at(at).is_none() {
            return true;
        }
        if self.move_ctx.run >= 2
            && !(self.blind() || self.hallucination())
            && !self.could_move_onto_boulder(at)
        {
            return false;
        }
        let hero = self.hero_coord();
        let step = (at.x as i32 - hero.x as i32, at.y as i32 - hero.y as i32);
        // a mine under the boulder may have killed her
        self.moverock(step, events) >= 0 && self.ending.game.is_none()
    }

    /// `test_move`'s rock, wall or iron bars at `to`: whether she passes.
    // not modelled: the hero who eats bars or rock, still_chewing (M7); the
    // options `autodig` and `mention_walls`, both off, with the lines "You
    // cannot pass through the bars." and "It's %s." of the latter (M8)
    // C: hack.c test_move
    pub(super) fn passes_obstacle(&mut self, to: Coord, events: &mut Vec<GameEvent>) -> bool {
        if self.blind() {
            self.feel_location(to, events);
        }
        let passes = self.passes_walls();
        if passes && self.may_passwall(to) {
            return true;
        }
        if self.plight.uinwater {
            say(events, Messages::there_is_an_obstacle(self.locale));
            return false;
        }
        if *self.level.get_tile(to) == Tile::IronBars {
            return passes || self.youmonst_data().is_some_and(passes_bars);
        }
        if self.is_db_wall(to) {
            say(events, Messages::drawbridge_is_up(self.locale));
        } else if passes && self.current_branch == BranchId::Sokoban {
            // the restriction stays even after the puzzle is solved
            say(events, Messages::sokoban_walls_resist(self.locale));
        }
        false
    }

    /// C `test_move`'s closed door for a step: the hero tries to open it
    /// (`doopen_indir`), which takes no time (C `context.move = (ux != u.ux
    /// || uy != u.uy)`); confused, stunned or fumbling, straight at it, she
    /// bumps into it (and spends the move) if impaired, else is told so.
    // not modelled: the option `autoopen`, on (M8); the forms that pass,
    // ooze or tunnel through (M7); a steed (M7)
    // C: hack.c test_move
    pub(super) fn closed_door_in_the_way(
        &mut self,
        from: Coord,
        to: Coord,
        move_cost: u32,
    ) -> Vec<GameEvent> {
        let (confused, stunned) = (self.confusion(), self.stunned());
        let fumble = self.uprop(Prop::Fumbling);
        let fumbling = fumble.intrinsic != 0 || fumble.extrinsic != 0;
        let mut events = Vec::new();
        if self.blind() {
            self.feel_location(to, &mut events);
        }
        if self.plight.uinwater {
            say(&mut events, Messages::there_is_an_obstacle(self.locale));
            self.nomul();
            return events;
        }
        if self.move_ctx.run == 0 && !confused && !stunned && !fumbling {
            _ = self.doopen_indir(to, &mut events);
            // the answer about her key takes no time either
            if let Some(PendingQuestion::Lock(q)) = &mut self.pending {
                q.moving = true;
            }
            let still = |s: &DoorState| matches!(s, DoorState::Closed | DoorState::Locked);
            if matches!(self.level.get_tile(to), Tile::Door { state, .. } if still(state)) {
                self.nomul();
            }
            return events;
        }
        if from.x == to.x || from.y == to.y {
            let impaired = self.blind() || stunned || self.acurr(Attr::Dex) < 10 || fumbling;
            say(
                &mut events,
                Messages::closed_door_ahead(impaired, self.locale),
            );
            if impaired {
                self.exercise(Attr::Dex, false, &mut events);
                self.scheduler.hero_act(move_cost);
            }
        }
        self.nomul();
        events
    }
}
