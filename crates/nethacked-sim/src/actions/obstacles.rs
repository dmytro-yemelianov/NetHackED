//! What stands in the way of the hero's step in C `test_move` (hack.c): a
//! boulder, rock, a wall, iron bars or a closed door.

use nethacked_arena::{ActorId, MApType};
use nethacked_data::mondata::amorphous;
use nethacked_data::Prop;
use nethacked_i18n::Messages;
use nethacked_types::{BranchId, Coord, DoorState, Tile};

use crate::events::GameEvent;
use crate::monmove::flags::passes_bars;
use crate::question::PendingQuestion;
use crate::uhitm::Shown;
use crate::world::{say, SimulationWorld};
use crate::Attr;

impl SimulationWorld {
    /// C `domove_bump_mon(mtmp, glyph)`: after the `m` prefix she does not
    /// attack the monster at `at` that she spots or remembers; it takes the
    /// move all the same.
    // C: hack.c domove_bump_mon
    pub(super) fn domove_bump_mon(
        &mut self,
        mtmp: ActorId,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if !self.move_ctx.nopick || self.move_ctx.travel {
            return false;
        }
        let marked = matches!(self.glyph_at(at), Shown::Warning | Shown::Invisible);
        let m = &self.arena.actors[mtmp];
        if !self.canspotmon(m) && !marked {
            return false;
        }
        if m.mon.m_ap_type != MApType::Nothing
            && !self.protection_from_shape_changers()
            && !self.sensemon(m)
        {
            self.stumble_onto_mimic(mtmp, events);
            return true;
        }
        let pardon = m.is_peaceful && !self.hallucination();
        let line = Messages::move_right_into(&self.monster_view(mtmp), pardon, self.locale);
        say(events, &line);
        true
    }

    /// `test_move`'s boulder (hack.c:1217): a runner who sees it stops unless
    /// she could move onto it, any other pushes it ([`Self::moverock`]).
    /// Whether she goes on.
    // not modelled: the message of `mention_walls`, off (M8)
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
        // tunneling monsters will chew before pushing
        if self.chews_rock() && !self.sokoban_rules() {
            return !self.still_chewing(at, events) && self.ending.game.is_none();
        }
        let hero = self.hero_coord();
        let step = (at.x as i32 - hero.x as i32, at.y as i32 - hero.y as i32);
        // a mine under the boulder may have killed her
        self.moverock(step, events) >= 0 && self.ending.game.is_none()
    }

    /// `test_move`'s rock, wall or iron bars at `to`: whether she passes.
    // not modelled: the options `autodig` and `mention_walls`, both off, with the lines "You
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
            if self.chews_bars() && self.still_chewing(to, events) {
                return false;
            }
            return passes || self.youmonst_data().is_some_and(passes_bars);
        }
        if self.chews_rock() {
            return !self.still_chewing(to, events); // eat the rock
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
    // not modelled: the option `autoopen`, on (M8)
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
        if self.passes_walls() || self.can_ooze(self.player_id) {
            if !self.passes_walls() {
                say(&mut events, Messages::ooze_under_door(true, self.locale));
            }
            self.steps_past_obstacle(from, to, move_cost, &mut events);
            return events;
        }
        if self.plight.uinwater {
            say(&mut events, Messages::there_is_an_obstacle(self.locale));
            self.nomul();
            return events;
        }
        if self.chews_rock() {
            // eat the door, and step on once she is through
            if !self.still_chewing(to, &mut events) && self.ending.game.is_none() {
                self.steps_past_obstacle(from, to, move_cost, &mut events);
            } else {
                self.nomul();
            }
            return events;
        }
        if self.youmonst_data().is_some_and(amorphous) {
            say(&mut events, Messages::ooze_under_door(false, self.locale));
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
            self.door_ahead(impaired, &mut events);
            if impaired {
                self.scheduler.hero_act(move_cost);
            }
        }
        self.nomul();
        events
    }
}
