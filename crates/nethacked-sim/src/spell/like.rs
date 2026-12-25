//! The spells that are duplicates of the effects of scrolls (C read.c
//! `seffects`) and potions (C potion.c `peffects`).

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `seffects(pseudo)` of the false book of a spell.
    // C: read.c seffects
    pub(super) fn scrolllike_spell(&mut self, book: ItemId, events: &mut Vec<GameEvent>) {
        let sobj = self.arena.items[book].clone();
        let otyp = self.otyp(book);
        if otyp == Some(K::SPE_IDENTIFY) {
            self.seffect_identify(&sobj, events); // exercises her itself
            return;
        }
        self.exercise(Attr::Wis, true, events); // just for trying
        match otyp {
            Some(K::SPE_REMOVE_CURSE) => self.seffect_remove_curse(&sobj, events),
            Some(K::SPE_MAGIC_MAPPING) => {
                self.seffect_magic_mapping(&sobj, events);
            }
            Some(K::SPE_CREATE_MONSTER) => {
                self.seffect_create_monster(book, events);
            }
            Some(K::SPE_CONFUSE_MONSTER) => self.seffect_confuse_monster(book, events),
            Some(K::SPE_DETECT_FOOD) => {
                self.seffect_food_detection(book, events);
            }
            Some(K::SPE_CAUSE_FEAR) => self.seffect_scare_monster(book, events),
            Some(K::SPE_CHARM_MONSTER) => {
                self.seffect_taming(book, events);
            }
            _ => {}
        }
    }

    /// C `peffects(pseudo)` of the false book of a spell.
    // C: potion.c peffects
    pub(super) fn potionlike_spell(&mut self, book: ItemId, events: &mut Vec<GameEvent>) {
        let otmp = self.arena.items[book].clone();
        self.peffects_of_spell(&otmp, events);
    }
}
