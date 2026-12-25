//! What a rider meets outside steed.c: a door, a stun, a boulder, a blast,
//! a new form.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::{nolimbs, slithy, touch_petrifies, verysmall};
use nethacked_data::WornMask;
use nethacked_i18n::monnam::{mon_nam, y_monnam};
use nethacked_i18n::{Messages, RiderLine, WaterPlace};
use nethacked_types::Coord;

use super::Dismount;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// Whether she rides and can fall: not from a cursed saddle.
    // C: part of timeout.c slip_or_trip
    pub(crate) fn saddle_lets_go(&self) -> bool {
        self.usteed().is_some_and(|steed| {
            let saddle = self.which_armor(steed, WornMask::W_SADDLE);
            !saddle.is_some_and(|s| self.is_cursed(s))
        })
    }

    /// The monster at `c`, or the steed there: it can be both you and a
    /// monster if you're swallowed or riding.
    // C: part of explode.c explode
    pub(crate) fn boom_target(&self, c: Coord) -> Option<ActorId> {
        let steed = self.usteed().filter(|_| self.hero_coord() == c);
        self.m_at(c).or(steed)
    }

    /// `polymon` of a rider: a steed whose touch petrifies, or one her new
    /// form cannot ride. A caller looks at `ending.game`.
    // C: part of polyself.c polymon
    pub(crate) fn form_on_steed(&mut self, events: &mut Vec<GameEvent>) {
        let Some(steed) = self.usteed() else {
            return;
        };
        let stony = self.mdat(steed).is_some_and(touch_petrifies);
        if stony && !self.stone_resistance() && self.rnl(3) != 0 {
            let who = mon_nam(&self.monster_view(steed), self.locale);
            self.rider_says(RiderLine::NoLongerResistant(&who), events);
            let killer = format!("riding {}", self.a_steed(steed));
            self.instapetrify(&killer, events);
            if self.ending.game.is_some() {
                return;
            }
        }
        if !self.can_ride(steed) {
            self.dismount_steed(Dismount::Poly, events);
        }
    }

    /// `test_move`: the closed door she walks into, or cannot lead her steed
    /// through, `impaired`.
    // C: part of hack.c test_move
    pub(crate) fn door_ahead(&mut self, impaired: bool, events: &mut Vec<GameEvent>) {
        if let Some(steed) = self.usteed().filter(|_| impaired) {
            let who = y_monnam(&self.monster_view(steed), self.locale);
            return self.rider_says(RiderLine::CannotLead(&who), events);
        }
        say(events, Messages::closed_door_ahead(impaired, self.locale));
        if impaired {
            self.exercise(Attr::Dex, false, events);
        }
    }

    /// Whether `#kick` asks a rider "Kick your steed?": her form has a leg to
    /// kick with.
    // C: part of dokick.c dokick
    pub fn can_kick_a_steed(&self) -> bool {
        let legless = |d| nolimbs(d) || slithy(d) || verysmall(d);
        !self.youmonst_data().is_some_and(legless)
    }

    /// `make_stunned` of a rider.
    // C: part of potion.c make_stunned
    pub(crate) fn rider_wobbles(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let rides = self.usteed().is_some();
        if rides {
            self.rider_says(RiderLine::Wobbles, events);
        }
        rides
    }

    /// `boulder_hits_pool`: she, or her steed, pushes the boulder in.
    // C: part of do.c boulder_hits_pool
    pub(crate) fn pushes_into(
        &mut self,
        boulder: ItemId,
        what: WaterPlace,
        events: &mut Vec<GameEvent>,
    ) {
        let steed = self.usteed().map(|s| self.monster_view(s));
        let steed = steed.map(|view| y_monnam(&view, self.locale));
        let name = self.the_xname_observe(boulder);
        let line = match steed {
            Some(steed) => Messages::steed_pushes_into(&steed, &name, what, self.locale),
            None => Messages::you_push_into(&name, what, self.locale),
        };
        say(events, &line);
    }
}
