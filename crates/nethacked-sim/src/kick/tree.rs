//! The kick of a tree (C dokick.c `kick_nondoor`): its fruit, or its bees.

use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::{KickLine, Messages};
use nethacked_types::{Coord, Tile};

use super::Aim;
use crate::attributes::Attr;
use crate::dig::MAY_HIT;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `kick_nondoor` of a tree: nothing, fruit or trouble, each of the last
    /// two once a tree.
    // C: dokick.c kick_nondoor
    pub(super) fn kick_tree(&mut self, aim: Aim, at: Coord, events: &mut Vec<GameEvent>) {
        if self.rn2(3) != 0 {
            if self.rn2(6) == 0 && !self.species_gone(M::KILLER_BEE) {
                if let Some(hears) = self.you_hear() {
                    say(events, &Messages::hears_tree_buzzing(hears, self.locale));
                }
            }
            return self.kick_ouch(aim, None, events);
        }
        // the stone of an arboreal level has neither happened to
        let (looted, swarm) = match *self.level.get_tile(at) {
            Tile::Tree { looted, swarm } => (looted, swarm),
            _ => (false, false),
        };
        if self.rn2(15) != 0 && !looted {
            self.fruit_falls(at, events);
            let looted = true;
            self.level.set_tile(at, Tile::Tree { looted, swarm });
        } else if !swarm {
            self.bees_swarm(at, events);
            let swarm = true;
            self.level.set_tile(at, Tile::Tree { looted, swarm });
        } else {
            self.kick_ouch(aim, None, events);
        }
    }

    /// `kick_nondoor`: the fruit of the tree at `at` flies about.
    // C: dokick.c kick_nondoor
    fn fruit_falls(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let fruit = self.rnd_treefruit_at(at);
        let nfruit = 8 - self.rnl(7);
        let Some(kind) = self.otyp(fruit) else { return };
        self.arena.items[fruit].quantity = nfruit;
        let owt = self.weight(fruit);
        self.arena.items[fruit].weight = owt;
        let plural = self.is_plural(fruit);
        let name = match plural {
            true => self.xname_observe(fruit),
            false => self.an_xname(fruit),
        };
        say(
            events,
            &Messages::falls_from_tree(&name, plural, self.locale),
        );
        let fell = self.scatter(at, 2, MAY_HIT, Some(fruit), events);
        let caught = nfruit.saturating_sub(fell.max(0) as u32);
        if caught != 0 {
            // `fruit` may be another part of the pile by now
            let left = self.mksobj(kind, true, false);
            self.arena.items[left].quantity = caught;
            let name = self.xname_observe(left);
            say(
                events,
                &Messages::caught_in_branches(caught, &name, self.locale),
            );
            self.dealloc_obj(left);
        }
        self.exercise(Attr::Dex, true, events);
        self.exercise(Attr::Wis, true, events); // a new food source
    }

    /// `kick_nondoor`: the bees of the tree at `at` come, each next to the
    /// one before.
    // C: dokick.c kick_nondoor
    fn bees_swarm(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let count = self.rnl(4) + 2;
        let bee = self.species_index(M::KILLER_BEE);
        let rules = std::sync::Arc::clone(&self.ruleset);
        let mut near = at;
        let mut made = false;
        for _ in 0..count {
            let Some(place) = self.enexto_maybe(near, bee.map(|m| &rules.monsters[m])) else {
                continue;
            };
            near = place;
            let flags = MmFlags::ANGRY | MmFlags::NOMSG;
            made |= self.makemon(bee, Some(near), flags, events).is_some();
        }
        let line = match made {
            true => KickLine::TreeOccupants,
            false => KickLine::StaleHoney,
        };
        self.kick_says(line, events);
    }
}
