//! C `slip_or_trip`: a fumbling hero trips over what lies here, slips on ice
//! or stumbles; a rider falls off her steed.

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId, MonsterSpeciesId, Prop};
use nethacked_i18n::monnam::{x_monnam, Article, SUPPRESS_SADDLE};
use nethacked_i18n::{Messages, RiderLine};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::monmove::flags::nodiag;
use crate::steed::Dismount;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `slip_or_trip`: the fumbling hero trips over the top object here,
    /// slips on ice, or stumbles; her steed slips, or she falls off it.
    // C: timeout.c slip_or_trip
    pub(super) fn slip_or_trip(&mut self, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        let tile = self.level.get_tile(here).clone();
        let mut otmp = self.arena.items_at_floor(here).first().copied();
        let steed = self.usteed();
        if steed.is_some() || (tile.is_pool() && !self.plight.uinwater) {
            otmp = None;
        }
        if let Some(id) = otmp {
            self.trip_over(id, events);
        } else if self.uprop(Prop::Fumbling).intrinsic & FROMOUTSIDE != 0
            || (tile.is_ice() && self.rn2(3) == 0)
        {
            // is fumbling from ice alone?
            let fumbling = self.uprop(Prop::Fumbling);
            let ice_only = fumbling.extrinsic == 0 && fumbling.intrinsic & !FROMOUTSIDE == 0;
            self.slips_on_ice(tile.is_ice(), events);
            // fumbling outside of ice while mounted always causes the hero to
            // fall from the saddle (unless it is cursed)
            if self.saddle_lets_go() && (!ice_only || self.rn2(3) == 0) {
                self.rider_says(RiderLine::LosesBalance, events);
                self.dismount_steed(Dismount::Fell, events);
                return;
            }
            let dex = self.acurr(Attr::Dex).max(0) as u32;
            if self.rn2(10 + dex) == 0 {
                // a grid bug keeps its way
                let (dx, dy) = match self.youmonst_data().is_some_and(nodiag) {
                    true => (self.plight.udx as isize, self.plight.udy as isize),
                    false => self.confdir().delta(),
                };
                let to = (here.x as isize + dx, here.y as isize + dy);
                // only if that is not back where this move started
                let u0 = self.plight.u0();
                if to != (u0.x as isize, u0.y as isize) {
                    self.hurtle(dx as i32, dy as i32, 1, false, events);
                }
            }
        } else if steed.is_none() {
            let case = self.rn2(4);
            let halluc = self.hallucination();
            say(events, Messages::fumble_on_foot(case, halluc, self.locale));
        } else if self.saddle_lets_go() {
            let feet = nethacked_i18n::makeplural(self.body_part(self.player_id, Part::Foot));
            let case = self.rn2(4);
            self.rider_says(RiderLine::Fumbles(case, &feet), events);
            self.dismount_steed(Dismount::Fell, events);
        }
    }

    /// `slip_or_trip`: she, or her steed, slips on the ice or off it.
    // C: part of timeout.c slip_or_trip
    fn slips_on_ice(&mut self, on: bool, events: &mut Vec<GameEvent>) {
        let steed = self.usteed().map(|s| self.monster_view(s));
        let slip = self.rn2(2) != 0;
        let Some(view) = steed else {
            return say(events, Messages::slip_on_ice(slip, on, self.locale));
        };
        let who = x_monnam(
            &view,
            Article::The,
            None,
            SUPPRESS_SADDLE,
            false,
            self.locale,
        );
        let who = &nethacked_i18n::capitalize_first(&who);
        self.rider_says(RiderLine::IceSlip { who, slip, on }, events);
    }

    /// C `slip_or_trip` over the object `id` on the hero's square: by name,
    /// or blind, a rock or "something"; a cockatrice corpse petrifies a hero
    /// without boots.
    // C: timeout.c slip_or_trip
    fn trip_over(&mut self, id: ItemId, events: &mut Vec<GameEvent>) {
        let Some(item) = self.arena.items.get(id).cloned() else {
            return;
        };
        // not modelled: iflags.last_msg == PLNMSG_ONE_ITEM_HERE ("it",
        // "they", "them"; M8).
        let what = if item.obj.dknown || !self.blind() {
            self.doname_observe(id)
        } else {
            Messages::trip_unseen(self.rocks_here(), self.locale).to_string()
        };
        if self.hallucination() {
            let line = Messages::egads_bites(&what, item.quantity == 1, self.locale);
            say(events, &line);
        } else {
            say(events, &Messages::trip_over(&what, self.locale));
        }
        let petrifies = item.is_corpse()
            && self.corpse_def(&item).is_some_and(|m| {
                m.id == Some(MonsterSpeciesId::COCKATRICE)
                    || m.id == Some(MonsterSpeciesId::CHICKATRICE)
            });
        let bare = self.worn_in(ArmorSlot::Boots).is_none();
        if bare && petrifies && !self.stone_resistance() {
            let name = self
                .corpse_def(&item)
                .map_or(String::new(), |m| m.name.clone());
            let killer = format!("tripping over {} corpse", nethacked_i18n::an(&name));
            self.instapetrify(&killer, events);
        }
    }

    /// The quantity of the first rock on the hero's square (C `sobj_at(ROCK,
    /// u.ux, u.uy)`), if any.
    fn rocks_here(&self) -> Option<u32> {
        let rocks = self.arena.items_at_floor(self.hero_coord());
        rocks.into_iter().find_map(|id| {
            let item = self.arena.items.get(id)?;
            let def = crate::actions::equipment::resolve_item_def(item, &self.ruleset)?;
            (def.id == Some(ItemKindId::ROCK)).then_some(item.quantity)
        })
    }
}
