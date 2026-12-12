//! What the hero's load and her reach stop: climbing up (C do.c `doup`),
//! and what `,` checks before it lifts (C hack.c `pickup_checks`, pickup.c
//! `lift_object`): reaching the floor, and the burden question a frontend
//! asks before it sends `PickUp` ([`SimulationWorld::pickup_question`]).

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::inventory::{encumbrance_tier, EncumbranceTier};
use nethacked_i18n::Messages;
use nethacked_types::Tile;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `doup`'s load check (do.c:1324-1328): on stairs up, a hero
    /// Stressed or worse is told "Your load is too heavy to climb the
    /// stairs." and the turn passes. Returns whether it stopped her.
    // C: do.c doup
    pub(crate) fn doup_too_heavy(&mut self, tile: &Tile, events: &mut Vec<GameEvent>) -> bool {
        let up = matches!(
            tile,
            Tile::Stairs { up: true } | Tile::BranchStairs { up: true, .. }
        );
        // not modelled: u_rooted (forms, M7), climbing out of a pit (M6),
        // stucksteed and u.ustuck (M7, M5), before the load
        if !up || self.hero_encumbrance() <= EncumbranceTier::Burdened {
            return false;
        }
        // C: "stairs", or "ladder" off STAIRS (the engine has no ladders)
        say(events, Messages::load_too_heavy_to_climb(true, self.locale));
        self.scheduler.hero_act(NORMAL_SPEED);
        true
    }

    /// The floor object `,` lifts next: the Amulet, an artifact or the Orb
    /// first, a corpse last.
    pub(crate) fn next_pickup(&self) -> Option<ItemId> {
        let here = self.hero_coord();
        let rank = |id: ItemId| {
            self.arena.items.get(id).map_or(0, |item| {
                let name = &item.name;
                if name.contains("Amulet") || name.starts_with("The ") || name.contains("Orb") {
                    100
                } else if name == "corpse" {
                    1
                } else {
                    10
                }
            })
        };
        let floor = self.arena.items_at_floor(here);
        floor.into_iter().max_by_key(|&id| rank(id))
    }

    /// C `can_reach_floor(check_pit)`: a levitating hero cannot.
    // C: engrave.c can_reach_floor
    pub(crate) fn can_reach_floor(&self) -> bool {
        // not modelled: engulfed or held in a hug (M5), the Planes of Air
        // and Water (M6), an unskilled rider (M7), a hiding ceiling
        // clinger (M7), and, unless flying or huge, the edge of a seen pit
        // or an escaped shaft (M6)
        !self.levitation()
    }

    /// C `pickup_checks`'s line when the hero cannot reach the floor (it
    /// takes no time): "You cannot reach anything here." while blind, else
    /// "You cannot reach the <surface>.".
    // C: hack.c pickup_checks
    pub(crate) fn cannot_reach_floor_line(&self) -> Option<String> {
        if self.can_reach_floor() {
            return None;
        }
        // not modelled: the bottom of a pit, an unskilled rider's line, and
        // a hole's or trap door's edge (M6, M7)
        Some(if self.blind() {
            Messages::cannot_reach_anything(self.locale).to_string()
        } else {
            let surface = self.surface(self.hero_coord());
            Messages::cannot_reach_surface(surface, self.locale)
        })
    }

    /// C `lift_object`'s question for the object `,` would lift next, or
    /// `None` when C would not ask: "You have much trouble lifting <it>.
    /// Continue?" when the lift takes the hero past both her burden and C's
    /// `pickup_burden` (default Stressed, options.c:7207). The engine itself
    /// never asks; a frontend asks before it sends `PickUp`.
    // C: pickup.c lift_object
    pub fn pickup_question(&self) -> Option<String> {
        let id = self.next_pickup()?;
        let item = self.arena.items.get(id)?;
        if !self.can_reach_floor() {
            return None;
        }
        // not modelled: a boulder in Sokoban, a loadstone or a rock
        // thrower's boulder (M6, M7), and a full knapsack (M4)
        // C carry_count: the whole stack lifts while `max_capacity() + owt
        // < 0`; a part of it is M4's (stacks), and gold's rounding with the
        // purse (GOLD_WT) too.
        let carried = self.hero_carried_weight();
        let after = carried.saturating_add(self.arena.calculate_total_weight(id));
        if !self.can_lift_weight(after) {
            return None;
        }
        // C flags.pickup_burden: the engine has no options, so C's default.
        let prev = self.hero_encumbrance().max(EncumbranceTier::Stressed);
        let next = encumbrance_tier(after, self.hero_weight_capacity());
        if next <= prev {
            return None;
        }
        let what = Messages::floor_object(&item.name, item.quantity, self.locale);
        Some(Messages::lift_question(next as u8, &what, self.locale))
    }
}
