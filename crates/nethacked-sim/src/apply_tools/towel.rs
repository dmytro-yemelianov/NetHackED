//! The towel (C apply.c `use_towel`).

use nethacked_arena::ItemId;
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_i18n::grammar::makeplural;
use nethacked_i18n::{Eyewear, Messages, Pushed, ToolLine};
use nethacked_types::Buc;

use crate::events::GameEvent;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// She wipes hands and face; a cursed towel soils them. True when it took
    /// the move.
    // C: apply.c use_towel
    pub(crate) fn use_towel(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let loc = self.locale;
        let hand = self.body_part(self.player_id, Part::Hand);
        if !self.freehand() {
            say(events, &Messages::no_free_hand_for_it(hand, loc));
            return false;
        } else if self.worn.ublindf == Some(obj) {
            say(events, ToolLine::TowelIsWorn.text(loc));
            return false;
        }
        let drying_feedback = self.uwep() == Some(obj);
        let cursed = self.arena.items[obj].buc == Buc::Cursed;
        if !((cursed && self.cursed_towel(obj, events)) || self.wipe_off(events)) {
            let face = self.body_part(self.player_id, Part::Face);
            say(
                events,
                &Messages::already_clean(face, &makeplural(hand), loc),
            );
            return false;
        }
        if self.is_wet_towel(obj) {
            self.dry_a_towel(obj, -1, drying_feedback, events);
        }
        true
    }

    /// What a cursed towel does two times in three.
    // C: part of `use_towel` (apply.c)
    fn cursed_towel(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let loc = self.locale;
        match self.rn2(3) {
            2 => {
                let old = self.uprop(Prop::Glib).intrinsic & TIMEOUT;
                let more = self.rn1(10, 3); // + 3..12
                self.make_glib(old as i32 + more, events);
                let hands = makeplural(self.body_part(self.player_id, Part::Hand));
                say(events, &Messages::hands_get_slimy(&hands, old != 0, loc));
                true
            }
            1 => {
                match self.worn.ublindf {
                    Some(worn) => self.push_eyewear(obj, worn, events),
                    None => {
                        let old = self.plight.ucreamed;
                        let more = self.rn1(10, 3) as u32;
                        self.plight.ucreamed += more;
                        let face = self.body_part(self.player_id, Part::Face);
                        say(events, &Messages::face_has_gunk(face, old != 0, loc));
                        let blinded = self.hero.afflictions.transient.blinded;
                        self.make_blinded(blinded + more, true, events);
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// The cursed towel shifts what she wears over her eyes, or it falls.
    // C: part of `use_towel` (apply.c)
    fn push_eyewear(&mut self, towel: ItemId, worn: ItemId, events: &mut Vec<GameEvent>) {
        let what = match self.otyp(worn) {
            Some(K::LENSES) => Eyewear::Lenses,
            kind if kind == self.otyp(towel) => Eyewear::OtherTowel,
            _ => Eyewear::Blindfold,
        };
        let cursed = self.arena.items[worn].buc == Buc::Cursed;
        let how = match cursed && self.rn2(2) != 0 {
            true => Pushed::CockEyed,
            false if cursed => Pushed::Crooked,
            false => Pushed::Off,
        };
        say(events, &Messages::you_push_eyewear(what, how, self.locale));
        if !cursed {
            self.blindf_off(Some(worn), events);
            self.dropx(worn, events);
        }
    }

    /// Her slippery hands, else the cream on her face; false: both are clean.
    // C: part of `use_towel` (apply.c)
    fn wipe_off(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let loc = self.locale;
        if self.glib() {
            self.make_glib(0, events);
            let hands = match self.worn.uarmg {
                None => makeplural(self.body_part(self.player_id, Part::Hand)),
                gloves => self.gloves_simple_name(gloves).into(),
            };
            say(events, &Messages::you_wipe_off_your(&hands, loc));
            return true;
        }
        if self.plight.ucreamed == 0 {
            return false;
        }
        let blinded = self.hero.afflictions.transient.blinded;
        self.hero.afflictions.transient.blinded = blinded.saturating_sub(self.plight.ucreamed);
        self.plight.ucreamed = 0;
        if self.blinded() {
            let face = self.body_part(self.player_id, Part::Face);
            say(events, &Messages::face_feels_clean(face, loc));
            return true;
        }
        say(events, ToolLine::GlopOff.text(loc));
        if !self.gulp_blnd_check(events) {
            self.hero.afflictions.transient.blinded = 1;
            self.make_blinded(0, true, events);
        }
        true
    }
}
