//! The scroll of fire.

use nethacked_arena::ItemId;
use nethacked_data::attack_tables::EXPL_FIERY;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::grammar::makeplural;
use nethacked_i18n::Messages;
use nethacked_types::{Buc, Coord, ItemClass};

use super::Reading;
use crate::attack_state::PlnMsg;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::monmove::lined::M_SEEN_FIRE;
use crate::question::ItemsAsk;
use crate::ray::c_oclass;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

/// C `ZT_SPELL_O_FIRE`: the zap type of the blast.
const ZT_SPELL_O_FIRE: i32 = 11;

impl SimulationWorld {
    /// The scroll burns, or a tower of flame explodes round her, or where a
    /// blessed one lets her say.
    // C: read.c seffect_fire
    pub(crate) fn seffect_fire(&mut self, sobj: ItemId, events: &mut Vec<GameEvent>) -> Reading {
        let already_known = self.oc_name_known(K::SCR_FIRE);
        let blessed = self.arena.items[sobj].buc == Buc::Blessed;
        let cval = self.bcsign(sobj);
        let mut dam = (2 * (self.rn1(3, 3) + 2 * cval) + 1) / 3;
        self.useup(sobj); // it's gone
        self.learnscrolltyp(K::SCR_FIRE);
        if self.confusion() {
            self.scroll_catches_fire(events);
        } else if self.plight.uinwater {
            say(events, Messages::water_vaporizes(true, self.locale));
            self.scroll_explodes(self.hero_coord(), dam, events);
        } else if blessed {
            if !already_known {
                say(events, Messages::this_is_a_fire_scroll(self.locale));
            }
            dam *= 5;
            // not modelled: getpos_sethilite of display_stinking_cloud_positions,
            // the squares the interface marks (M8)
            let prompt = Messages::explosion_where(self.locale);
            say(events, prompt);
            let ask = ItemsAsk::ExplodeWhere { dam };
            self.ask_items(ask, prompt.into(), Vec::new());
            return Reading::Asked;
        } else {
            self.fire_erupts(self.hero_coord(), dam, events);
        }
        Reading::Gone
    }

    /// A confused reading burns her hands.
    // C: part of read.c seffect_fire
    fn scroll_catches_fire(&mut self, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let hands = makeplural(self.body_part(self.player_id, Part::Hand));
        if self.plight.uinwater {
            say(events, Messages::water_vaporizes(false, loc));
        } else if self.fire_resistance() {
            // not modelled: shieldeff, a display effect (M8)
            self.monstseesu(M_SEEN_FIRE);
            let (blind, feel) = (self.blind(), self.you_feel());
            say(
                events,
                &Messages::pretty_scroll_fire(&hands, blind, feel, loc),
            );
        } else {
            self.monstunseesu(M_SEEN_FIRE);
            say(events, &Messages::scroll_burns_hands(&hands, loc));
            self.losehp(1, Killer::an("scroll of fire"), events);
        }
    }

    /// The blessed scroll's explosion at `at`; `None`: Escape. Too far a reach
    /// burns her.
    // C: part of read.c seffect_fire
    pub(crate) fn fire_explodes(
        &mut self,
        at: Option<Coord>,
        dam: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let cc = at.filter(|c| self.can_center_cloud(*c));
        self.fire_erupts(cc.unwrap_or(self.hero_coord()), dam, events);
    }

    // C: part of read.c seffect_fire
    fn fire_erupts(&mut self, cc: Coord, dam: i32, events: &mut Vec<GameEvent>) {
        if cc == self.hero_coord() {
            let line = Messages::tower_of_flame(self.locale);
            self.say_flagged(events, line, PlnMsg::TowerOfFlame); // for explode()
            self.burn_away_slime(events);
        }
        self.scroll_explodes(cc, dam, events);
    }

    fn scroll_explodes(&mut self, cc: Coord, dam: i32, events: &mut Vec<GameEvent>) {
        let olet = c_oclass(ItemClass::Scroll);
        self.explode(cc, ZT_SPELL_O_FIRE, dam, olet, EXPL_FIERY, events);
    }
}
