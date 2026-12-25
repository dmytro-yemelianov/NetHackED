//! Reading what is written on a shirt or an apron (C `read.c`).

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_core::conducts::record_read;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::ArmorSlot;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::objnam::{apron_text, tshirt_text};
use nethacked_i18n::Messages;
use nethacked_types::{ItemClass, Locale};

use crate::actions::wear_text;
use crate::events::GameEvent;
use crate::untrap::GetobjOk;
use crate::world::{say, SimulationWorld};

/// C `MAX_ERODE` (obj.h).
const MAX_ERODE: u32 = 3;

impl SimulationWorld {
    /// C `ubirthday`, which the engine has not: its own number of a game is
    /// the seed.
    pub(crate) fn ubirthday(&self) -> u32 {
        self.seed as u32
    }

    /// C `tshirt_text` or `apron_text` and `erode_obj_text`'s arguments for
    /// `wipeout_text`: how many letters the garment's erosion took, and the
    /// seed that takes always the same ones.
    // C: read.c erode_obj_text
    fn garment_text(&self, item: &ItemRecord) -> Option<(&'static str, u32, u32)> {
        let o_id = item.obj.o_id;
        let text = match self.kind_of(item) {
            Some(K::T_SHIRT) => tshirt_text(o_id),
            Some(K::ALCHEMY_SMOCK) => apron_text(o_id),
            _ => return None,
        };
        let erosion = u32::from(item.erosion.max(item.obj.oeroded2));
        let cnt = text.len() as u32 * erosion / (2 * MAX_ERODE);
        Some((text, cnt, o_id ^ self.ubirthday()))
    }

    /// What `xname_flags` shows of a garment's text once the game is over;
    /// before that, nothing. After the end no draw counts.
    pub(crate) fn written_at_the_end(&self, item: &ItemRecord) -> String {
        let text = self.game_end().and_then(|_| self.garment_text(item));
        text.map_or_else(String::new, |(text, cnt, seed)| {
            wear_text(text, cnt, seed, &mut |_| 0)
        })
    }

    /// `doread` of a T-shirt, an alchemy smock or a Hawaiian shirt; false for
    /// any other object.
    // C: read.c doread
    pub(crate) fn read_garment(&mut self, id: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let otyp = self.otyp(id);
        let shirt = matches!(otyp, Some(K::T_SHIRT | K::HAWAIIAN_SHIRT));
        if !shirt && otyp != Some(K::ALCHEMY_SMOCK) {
            return false;
        }
        if self.blind() {
            say(events, Messages::no_braille_writing(self.locale));
            return true;
        }
        // can't read shirt worn under suit (under cloak is ok though)
        if let Some(uarm) = self.worn_in(ArmorSlot::Suit) {
            if shirt && self.worn_in(ArmorSlot::Shirt) == Some(id) {
                let suit = match self.locale {
                    Locale::En => self.shk_your(uarm) + self.suit_simple_name(uarm),
                    Locale::Uk => self.suit_simple_name(uarm).into(),
                };
                let unpaid = self.arena.items[id].obj.unpaid;
                let line = Messages::shirt_is_obscured(unpaid, &suit, self.locale);
                say(events, &line);
                return true;
            }
        }
        self.scheduler.hero_act(NORMAL_SPEED);
        let item = self.arena.items[id].clone();
        if otyp == Some(K::HAWAIIAN_SHIRT) {
            let line = Messages::shirt_design(item.obj.o_id, self.ubirthday(), self.locale);
            say(events, &line);
            return true;
        }
        record_read(&mut self.conducts);
        let Some((text, cnt, seed)) = self.garment_text(&item) else {
            return true;
        };
        let mesg = self.wipeout_text(text, cnt, seed);
        // we will be displaying a sentence; need ending punctuation
        let endpunct = match mesg.chars().last() {
            Some(c) if !".!?".contains(c) => ".",
            _ => "",
        };
        say(events, Messages::it_reads(self.locale));
        say(events, &format!("\"{mesg}\"{endpunct}"));
        true
    }

    // C: read.c read_ok
    pub fn read_ok(&self, obj: Option<ItemId>) -> GetobjOk {
        match obj.and_then(|obj| self.oclass(obj)) {
            None => GetobjOk::Exclude,
            Some(ItemClass::Scroll | ItemClass::Spellbook) => GetobjOk::Suggest,
            Some(_) => GetobjOk::Downplay,
        }
    }
}
