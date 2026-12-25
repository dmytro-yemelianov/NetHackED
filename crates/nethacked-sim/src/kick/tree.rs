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
    /// `kick_nondoor` of a tree at `at`: nothing, fruit or trouble.
    // C: dokick.c kick_nondoor
    pub(super) fn kick_tree(
        &mut self,
        aim: Aim,
        at: Coord,
        (looted, swarm): (bool, bool),
        events: &mut Vec<GameEvent>,
    ) {
        if self.rn2(3) != 0 {
            if self.rn2(6) == 0 && !self.species_gone(M::KILLER_BEE) {
                if let Some(hears) = self.you_hear() {
                    say(events, &Messages::hears_buzzing(hears, self.locale)); // a warning
                }
            }
            self.kick_ouch(aim, None, events);
        } else if self.rn2(15) != 0 && !looted {
            self.tree_sheds_fruit(at, events);
            let looted = true;
            self.level.set_tile(at, Tile::Tree { looted, swarm });
        } else if !swarm {
            self.tree_swarms(at, events);
            let swarm = true;
            self.level.set_tile(at, Tile::Tree { looted, swarm });
        } else {
            self.kick_ouch(aim, None, events);
        }
    }

    // C: part of dokick.c kick_nondoor
    fn tree_sheds_fruit(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let treefruit = self.rnd_treefruit_at(at);
        let nfruit = 8 - self.rnl(7); // two or more: C's "An apple falls" is never told
        let frtype = self.otyp(treefruit).expect("a fruit");
        self.arena.items[treefruit].quantity = nfruit;
        self.set_own_weight(treefruit);
        let name = self.xname_observe(treefruit);
        say(events, &Messages::fruit_falls(&name, self.locale));
        let nfall = self.scatter(at, 2, MAY_HIT, Some(treefruit), events);
        let caught = i64::from(nfruit) - nfall;
        if caught != 0 {
            // scatter left some in the tree, but treefruit may not refer to
            // the correct object
            let rest = self.mksobj(frtype, true, false);
            self.arena.items[rest].quantity = caught as u32;
            let name = self.xname_observe(rest);
            let line = Messages::fruit_caught(caught, &name, self.locale);
            say(events, &line);
            self.dealloc_obj(rest);
        }
        self.exercise(Attr::Dex, true, events);
        self.exercise(Attr::Wis, true, events); // discovered a new food source!
    }

    // C: part of dokick.c kick_nondoor
    fn tree_swarms(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let cnt = self.rnl(4) + 2;
        let bee = self.species_index(M::KILLER_BEE);
        let rules = std::sync::Arc::clone(&self.ruleset);
        let (mut mm, mut made) = (at, false);
        for _ in 0..cnt {
            let place = self.enexto_maybe(mm, bee.map(|b| &rules.monsters[b]));
            let Some(next) = place else { continue };
            mm = next;
            let flags = MmFlags::ANGRY | MmFlags::NOMSG;
            made |= self.makemon(bee, Some(mm), flags, events).is_some();
        }
        let line = match made {
            true => KickLine::TreeOccupants,
            false => KickLine::StaleHoney,
        };
        self.kick_says(line, events);
    }
}
