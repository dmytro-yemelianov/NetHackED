//! What the hero's load and her reach stop: climbing up (C do.c `doup`),
//! and what `,` checks before it lifts (C hack.c `pickup_checks`).

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::inventory::EncumbranceTier;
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
        // stucksteed and u.ustuck (M7, M5b), before the load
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
        let floor = self.arena.items_at_floor(here);
        floor.into_iter().rev().max_by_key(|&id| rank(id))
    }

    /// C `can_reach_floor(check_pit)`: a levitating hero cannot.
    // C: engrave.c can_reach_floor
    pub fn can_reach_floor(&self) -> bool {
        // not modelled: engulfed or held in a hug (M5b), the Planes of Air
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
