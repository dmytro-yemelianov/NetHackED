//! Traps, water and lava under what flies (C dothrow.c `hurtle`, `hurtle_step`, `throwit`),
//! card W1.

use nethacked_arena::ItemId;
use nethacked_i18n::{LiquidLine, Messages};
use nethacked_types::{Coord, TrapType};

use crate::events::GameEvent;
use crate::memory::trapname;
use crate::mtrap::mintrapflags::NO_TRAP_FLAGS;
use crate::mtravel::is_pit;
use crate::sight::UTrapType;
use crate::trap::pits::is_hole;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `hurtle_step`'s trap on the path (dothrow.c:944-966), when she does not
    /// stop short of it: `Some` of its return when the trap ends the step.
    // C: dothrow.c hurtle_step
    pub(super) fn hurtle_trap(
        &mut self,
        at: Coord,
        range: &mut i32,
        via_jumping: bool,
        ev: &mut Vec<GameEvent>,
    ) -> Option<bool> {
        let ttyp = self.trap_at(at)?;
        if ttyp == TrapType::MagicPortal {
            self.dotrap(at, NO_TRAP_FLAGS, ev);
            return Some(false);
        } else if ttyp == TrapType::VibratingSquare {
            say(ev, Messages::square_vibrates(self.locale));
            self.dotrap(at, NO_TRAP_FLAGS, ev); // doesn't print messages
        } else if ttyp == TrapType::Fire {
            self.dotrap(at, NO_TRAP_FLAGS, ev);
        } else if (is_pit(ttyp) || is_hole(ttyp)) && self.sokoban_rules() {
            // air currents overcome the recoil in Sokoban; the caller of a
            // jump does its last step and enters the trap
            if !via_jumping {
                self.dotrap(at, NO_TRAP_FLAGS, ev);
            }
            *range = 0;
            return Some(true);
        } else {
            // a pit of the map, with no trap record, is in plain sight
            let seen = self.level.traps.get(&at);
            if seen.is_none_or(|t| t.tseen) {
                let name = trapname(ttyp);
                say(ev, &Messages::pass_right_over(name, self.locale));
            }
        }
        None
    }

    /// `hurtle_step`'s water and lava on the path: whether the hero fell in,
    /// which ends her flight. `stopping_short` is the last step of a jump.
    // C: dothrow.c hurtle_step
    pub(super) fn hurtles_over_liquid(
        &mut self,
        at: Coord,
        stopping_short: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let tile = self.level.get_tile(at).clone();
        if self.is_pool(at) && !self.plight.uinwater {
            let aloft = self.levitation() || self.flying() || self.wwalking();
            if tile.is_waterwall() || !aloft {
                // couldn't move while hurtling; allow movement now so that
                // drown() will give a chance to crawl out of pool and survive
                self.moveloop.multi = 0;
                self.hero.afflictions.transient.helpless = 0;
                self.drown(events);
                return true;
            }
            let over = match self.is_moat(at) {
                true => LiquidLine::OverMoat,
                false => LiquidLine::OverPool,
            };
            if !self.is_waterlevel() && !stopping_short {
                self.norep(events, over.text(self.locale));
            }
        } else if tile.is_lava() && !stopping_short {
            self.norep(events, LiquidLine::OverLava.text(self.locale));
        }
        false
    }

    /// Some sound effects when the missile lands in water or lava.
    // C: dothrow.c throwit
    pub(super) fn splash_of_landing(&self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        if self.deaf() || self.plight.uinwater {
            return;
        }
        let tile = self.level.get_tile(at);
        let item = &self.arena.items[obj];
        let burns = || self.damageable(item.class, self.otyp(obj)).flammable;
        if tile.is_pool() || (tile.is_lava() && !burns()) {
            let line = Messages::splash_or_plop(item.weight > 9, self.locale);
            say(events, line);
        }
    }

    /// `hurtle`'s hero in a trap: what holds her, and she stays.
    // C: dothrow.c hurtle
    pub(super) fn anchored_by_trap(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.plight.utrap == 0 {
            return false;
        }
        let what = match self.plight.utraptype {
            UTrapType::Web => "web",
            UTrapType::Lava => "lava",
            UTrapType::InFloor => self.surface(self.hero_coord()),
            UTrapType::BuriedBall => "buried ball",
            _ => "trap",
        };
        say(events, &Messages::anchored_by(what, self.locale));
        self.nomul();
        true
    }
}
