//! What the hero's load, her reach and what holds her stop: climbing up
//! and down (C do.c `doup`, `dodown`), and what `,` checks before it lifts
//! (C hack.c `pickup_checks`).

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::inventory::EncumbranceTier;
use nethacked_data::mondata::ceiling_hider;
use nethacked_data::MonsterSize;
use nethacked_i18n::monnam::y_monnam;
use nethacked_i18n::{LiquidLine, Messages};
use nethacked_types::{AttackType, TrapType};

use crate::events::GameEvent;
use crate::mdeath::sticks;
use crate::mgear::species::attacktype;
use crate::mtrap::mintrapflags::TOOKPLUNGE;
use crate::mtravel::is_pit;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `doup`'s checks on stairs up (do.c:1321-1328): a hero held or
    /// engulfed stays (`u_stuck_cannot_go`), and one Stressed or worse is
    /// told "Your load is too heavy to climb the stairs."; the turn passes.
    /// Returns whether it stopped her.
    // C: do.c doup
    pub(crate) fn doup_too_heavy(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.stucksteed(true, events) {
            return true; // no time
        }
        if self.u_stuck_cannot_go(true, events) {
            self.scheduler.hero_act(NORMAL_SPEED);
            return true;
        }
        if self.hero_encumbrance() <= EncumbranceTier::Burdened {
            return false;
        }
        let stairs = !self.on_ladder(self.hero_coord());
        say(
            events,
            Messages::load_too_heavy_to_climb(stairs, self.locale),
        );
        self.scheduler.hero_act(NORMAL_SPEED);
        true
    }

    /// C `dodown`'s checks before the stairs: a form that cannot move,
    /// levitation, then a hero held
    /// or engulfed (`u_stuck_cannot_go`). True when `>` stops here; the turn
    /// passes.
    // C: do.c dodown
    pub(crate) fn dodown_checks(&mut self, events: &mut Vec<GameEvent>) -> bool {
        self.set_move_cmd(b'>' as i32, 0);
        if self.u_rooted(events) {
            self.scheduler.hero_act(NORMAL_SPEED);
            return true;
        }
        if self.dodown_levitation(events) {
            return true;
        }
        if self.dodown_out_of_hiding(events) {
            self.scheduler.hero_act(NORMAL_SPEED); // need '>' again to go down
            return true;
        }
        if self.u_stuck_cannot_go(false, events) {
            self.scheduler.hero_act(NORMAL_SPEED);
            return true;
        }
        false
    }

    /// `dodown` of a hidden ceiling hider: she comes down on the water, the
    /// objects and the trap there. Whether she was one.
    // C: do.c dodown
    fn dodown_out_of_hiding(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if !self.plight.uundetected || !self.youmonst_data().is_some_and(ceiling_hider) {
            return false;
        }
        self.plight.uundetected = false;
        let here = self.hero_coord();
        if self.flying() {
            say(events, LiquidLine::OutOfHiding.text(self.locale)); // lurker above
            return true;
        }
        let surface = self.surface(here);
        say(events, &Messages::drops_to_the(surface, self.locale)); // piercer
        let tile = self.level.get_tile(here);
        if tile.is_pool() || tile.is_lava() {
            self.pooleffects(false, events);
        } else {
            self.autopickup(events);
            if self.level.traps.contains_key(&here) {
                self.dotrap(here, TOOKPLUNGE, events);
            }
        }
        true
    }

    /// `dodown` where no stairs lead down: into the pit or the hole she
    /// stands beside.
    // not modelled: flags.autodig, off (M8): use_pick_axe2(uwep) at (0,0,1)
    // C's jump through a hole asks Can_fall_thru and clamp_hole_destination,
    // but no hero gets there: `uescaped_shaft` answers for every hole she
    // sees, and `dotrap` makes both calls (fall_through).
    // C: do.c dodown
    // C: dungeon.c Can_fall_thru; trap.c clamp_hole_destination
    pub(crate) fn dodown_no_stairs(&mut self, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        if self.uteetering_at_seen_pit(here) || self.uescaped_shaft(here) {
            self.dotrap(here, TOOKPLUNGE, events);
            self.scheduler.hero_act(NORMAL_SPEED);
        } else {
            let square = self.trap_at(here) == Some(TrapType::VibratingSquare);
            say(events, Messages::no_stairs_down(square, self.locale));
        }
    }

    /// The object `,` lifts next from [`Self::pickup_pile`]: the Amulet, an
    /// artifact or the Orb first, a corpse last.
    pub(crate) fn next_pickup(&self) -> Option<ItemId> {
        let rank = |id: ItemId| {
            self.arena.items.get(id).map_or(0, |item| {
                // the real Amulet, or an artifact (the Orbs among them)
                if super::items::is_real_amulet(item) || item.artifact_id.is_some() {
                    100
                } else if self.otyp_of(item) == Some(nethacked_data::ItemKindId::CORPSE) {
                    1
                } else {
                    10
                }
            })
        };
        // the pile runs top first: of equal ranks, `max_by_key` keeps the
        // last of the reversed run, which is the top one
        let pile = self.pickup_pile();
        pile.into_iter().rev().max_by_key(|&id| rank(id))
    }

    /// C `can_reach_floor(check_pit)`: an engulfed hero cannot, nor one held
    /// in a hug, levitating or riding unskilled (but on the Planes of Air and Water), nor, with `check_pit`, one at the edge of a pit
    /// she sees or of a hole that did not take her.
    // C: engrave.c can_reach_floor
    pub fn can_reach_floor(&self, check_pit: bool) -> bool {
        let hugged = self.plight.ustuck.is_some_and(|m| {
            !self.youmonst_data().is_some_and(sticks)
                && self.mdat(m).is_some_and(|d| attacktype(d, AttackType::Hug))
        });
        let floats = self.levitation() && !self.is_airlevel() && !self.is_waterlevel();
        if self.plight.uswallow || hugged || floats || self.unskilled_rider().is_some() {
            return false;
        }
        if self.plight.uundetected && self.youmonst_data().is_some_and(ceiling_hider) {
            return false;
        }
        let huge = self
            .youmonst_data()
            .is_some_and(|d| d.size >= MonsterSize::Huge);
        if self.flying() || huge {
            return true;
        }
        let here = self.hero_coord();
        !(check_pit && (self.uteetering_at_seen_pit(here) || self.uescaped_shaft(here)))
    }

    /// C `can_reach_floor(t && is_pit(t->ttyp))`, `t` the trap under the hero.
    pub fn can_reach_floor_here(&self) -> bool {
        self.can_reach_floor(self.trap_at(self.hero_coord()).is_some_and(is_pit))
    }

    /// C `pickup_checks`'s line when the hero cannot reach the floor (it
    /// takes no time): the bottom of the pit she stands beside, "You cannot
    /// reach anything here." while blind, else "You cannot reach the
    /// <surface>.".
    // C: hack.c pickup_checks
    pub(crate) fn cannot_reach_floor_line(&self) -> Option<String> {
        if self.can_reach_floor_here() {
            return None;
        }
        let here = self.hero_coord();
        if let Some(steed) = self.unskilled_rider() {
            let steed = y_monnam(&self.monster_view(steed), self.locale);
            return Some(Messages::rider_cant_reach(&steed, self.locale));
        }
        // if there's a hole here, any objects here clearly aren't at the
        // bottom, so only check for pits
        Some(if self.uteetering_at_seen_pit(here) {
            Messages::cannot_reach_surface("bottom of the pit", self.locale)
        } else if self.blind() {
            Messages::cannot_reach_anything(self.locale).to_string()
        } else {
            let surface = match self.trap_at(here) {
                Some(TrapType::Hole) => "edge of the hole",
                Some(TrapType::TrapDoor) => "trap door",
                _ => self.surface(here),
            };
            Messages::cannot_reach_surface(surface, self.locale)
        })
    }
}

#[cfg(test)]
mod pickup_tests {
    use super::*;
    use nethacked_arena::ItemLocation;
    use nethacked_data::{create_item_record, ItemKindId};
    use nethacked_types::Buc;

    #[test]
    fn next_pickup_ranks_by_kind_and_artifact_not_by_name() {
        let mut sim = SimulationWorld::new_with_seed(6);
        let here = ItemLocation::Floor(sim.hero_coord());
        let put = |sim: &mut SimulationWorld, kind, name: Option<&str>| {
            let mut rec = create_item_record(kind, here.clone(), Buc::Uncursed);
            if let Some(name) = name {
                rec.name = name.into();
            }
            sim.arena.spawn_item(rec)
        };
        let corpse = put(&mut sim, ItemKindId::CORPSE, None);
        // a dagger "named" like an artifact is a dagger; a plain amulet is no Amulet of Yendor
        let fake = put(&mut sim, ItemKindId::DAGGER, Some("The Orb of Fate"));
        let life = put(&mut sim, ItemKindId::AMULET_OF_LIFE_SAVING, None);
        assert_eq!(sim.next_pickup(), Some(life), "top of equal ranks");
        let orb = put(&mut sim, ItemKindId::ART_ORB_OF_FATE, None);
        let _top = put(&mut sim, ItemKindId::DAGGER, None);
        assert_eq!(sim.next_pickup(), Some(orb), "an artifact first");
        let yendor = put(&mut sim, ItemKindId::AMULET_OF_YENDOR, None);
        let _ = (corpse, fake);
        assert_eq!(
            sim.next_pickup(),
            Some(yendor),
            "the Amulet of Yendor on top"
        );
    }
}
