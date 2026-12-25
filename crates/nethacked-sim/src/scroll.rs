//! What a scroll does as it is read (C `read.c` `seffects`): the dispatch,
//! and how the reading ends. The spells whose false book works like a scroll
//! share the handlers (`spell/like.rs`).

mod armor;
mod fire;
pub(crate) mod genocide;
mod minds;
mod weapon;

pub(crate) use armor::is_elven_armor;

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_data::ItemKindId as K;

use crate::actions::equipment::resolve_item_def;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::question::QuestionRow;
use crate::world::SimulationWorld;

/// How `seffects` left the scroll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reading {
    /// Still to be used up; `known` is C's `gk.known`.
    Done { known: bool },
    /// The effect used it up (C's `sobj` is null).
    Gone,
    /// C is still inside the effect's question: the answer ends the reading.
    Asked,
}

impl From<bool> for Reading {
    fn from(known: bool) -> Self {
        Reading::Done { known }
    }
}

impl SimulationWorld {
    /// A scroll that she can read: its lines, its effect, and what she learns.
    // C: read.c doread
    pub(crate) fn read_scroll(&mut self, id: ItemId, events: &mut Vec<GameEvent>) {
        let scroll = self.arena.items[id].clone();
        let blank = self.doread_scroll(id, &scroll, events);
        let reading = match blank {
            true => Reading::Done { known: true },
            false => self.seffects(id, &scroll, events),
        };
        if let Reading::Done { known } = reading {
            self.doread_learns(&scroll, known);
            self.useup_read(id);
        }
    }

    /// `seffects` of the scroll `id`, whose copy is `sobj`. Those that the
    /// engine uses up first exercise her themselves.
    // C: read.c seffects
    fn seffects(&mut self, id: ItemId, sobj: &ItemRecord, events: &mut Vec<GameEvent>) -> Reading {
        let kind = self.otyp_of(sobj);
        let known = match kind {
            Some(K::SCR_TELEPORTATION) => self.seffect_teleportation(sobj, events),
            Some(K::SCR_IDENTIFY) => {
                // the type is known after it: doread_learns adds nothing
                self.seffect_identify(sobj, events);
                false
            }
            Some(K::SCR_CHARGING) => {
                self.seffect_charging(sobj, events);
                false
            }
            _ => return self.seffects_in_pack(kind, id, sobj, events),
        };
        match self.pending.is_some() {
            true => Reading::Asked,
            false => known.into(),
        }
    }

    // C: part of read.c seffects
    fn seffects_in_pack(
        &mut self,
        kind: Option<K>,
        id: ItemId,
        sobj: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> Reading {
        if resolve_item_def(sobj, &self.ruleset).is_some_and(|def| def.oc_magic) {
            self.exercise(Attr::Wis, true, events); // just for trying
        }
        match kind {
            Some(K::SCR_REMOVE_CURSE) => {
                self.seffect_remove_curse(sobj, events);
                false.into()
            }
            Some(K::SCR_ENCHANT_ARMOR) => self.seffect_enchant_armor(id, events),
            Some(K::SCR_DESTROY_ARMOR) => self.seffect_destroy_armor(id, events),
            Some(K::SCR_CONFUSE_MONSTER) => {
                self.seffect_confuse_monster(id, events);
                false.into()
            }
            Some(K::SCR_SCARE_MONSTER) => {
                self.seffect_scare_monster(id, events);
                false.into()
            }
            Some(K::SCR_CREATE_MONSTER) => self.seffect_create_monster(id, events).into(),
            Some(K::SCR_ENCHANT_WEAPON) => self.seffect_enchant_weapon(id, events),
            Some(K::SCR_TAMING) => self.seffect_taming(id, events).into(),
            Some(K::SCR_GENOCIDE) => self.seffect_genocide(id, events),
            Some(K::SCR_FIRE) => self.seffect_fire(id, events),
            Some(K::SCR_AMNESIA) => self.seffect_amnesia(id, events).into(),
            Some(K::SCR_LIGHT) => self.seffect_light(id, events).into(),
            Some(K::SCR_EARTH) => self.seffect_earth(sobj, events).into(),
            Some(K::SCR_PUNISHMENT) => self.seffect_punishment(id, events).into(),
            Some(K::SCR_STINKING_CLOUD) => {
                self.seffect_stinking_cloud(id, events);
                Reading::Asked
            }
            Some(K::SCR_MAGIC_MAPPING) => self.seffect_magic_mapping(sobj, events).into(),
            Some(K::SCR_MAIL) => self.seffect_mail(sobj, events).into(),
            _ => self.detecting_scroll(kind, id, events),
        }
    }

    /// The scroll's kind keeps it in the pack while it works: the others the
    /// engine uses up first.
    pub(crate) fn scroll_goes_last(kind: Option<K>) -> bool {
        !matches!(
            kind,
            Some(K::SCR_TELEPORTATION | K::SCR_IDENTIFY | K::SCR_CHARGING | K::SCR_REMOVE_CURSE)
                | Some(K::SCR_BLANK_PAPER)
                | None
        )
    }

    /// The end of `doread` for a scroll that worked while in the pack.
    // C: part of read.c doread
    pub(crate) fn useup_read(&mut self, id: ItemId) {
        let last = self.arena.items.get(id).map(|item| self.otyp_of(item));
        if last.is_some_and(Self::scroll_goes_last) {
            self.useup(id);
        }
    }

    /// The answer to the effect's question ended the reading of `id`: C goes on
    /// in `doread`, with `known`.
    // C: part of read.c doread
    pub(crate) fn reading_ends(&mut self, id: ItemId, known: bool) {
        let Some(scroll) = self.arena.items.get(id).cloned() else {
            return;
        };
        self.doread_learns(&scroll, known);
        self.useup_read(id);
    }

    /// The one row of a question that comes back to the scroll `id`.
    fn scroll_row(&self, id: ItemId) -> QuestionRow {
        QuestionRow {
            item: id,
            letter: self.inv_letter(id),
            text: String::new(),
        }
    }

    /// `seffects` of the scrolls that detect.
    // C: part of read.c seffects
    fn detecting_scroll(
        &mut self,
        kind: Option<K>,
        id: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Reading {
        match kind {
            Some(K::SCR_GOLD_DETECTION) => self.seffect_gold_detection(id, events),
            Some(K::SCR_FOOD_DETECTION) => self.seffect_food_detection(id, events),
            _ => {}
        }
        false.into()
    }

    /// C `strange_feeling` of a scroll still in the pack, which uses it up.
    // C: part of potion.c strange_feeling
    pub(super) fn strange_reading(
        &mut self,
        id: ItemId,
        txt: &str,
        events: &mut Vec<GameEvent>,
    ) -> Reading {
        let scroll = self.arena.items[id].clone();
        self.strange_feeling(&scroll, txt, events);
        self.useup(id);
        Reading::Gone
    }
}
