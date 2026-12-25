//! Slippery fingers (C do_wear.c `glibr`): each turn the rings and the
//! weapons that nothing holds slide off and drop.

use nethacked_arena::ItemId;
use nethacked_core::inventory::EncumbranceTier;
use nethacked_data::mondata::nolimbs;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::grammar::{makeplural, makesingular, otense};
use nethacked_i18n::{Messages, Slipping};
use nethacked_types::{Buc, Locale, RingHand};
use serde::{Deserialize, Serialize};

use crate::events::GameEvent;
use crate::trap::parts::Part;
use crate::turn_rest::TurnStage;
use crate::world::{say, SimulationWorld};

/// What `glibr` has still to do. A levitation ring that slides off may set
/// her down on a trap that asks, and she drops the ring where she is then.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slips {
    /// A ring that is off and not dropped yet.
    drop: Option<ItemId>,
    /// The rings that slide off.
    rings: Vec<ItemId>,
    /// The weapons' turn is still to come.
    weapons: bool,
    /// C `xfl`: something slid off before.
    also: bool,
}

impl SimulationWorld {
    /// The start of C `glibr()`: which rings slide off, and the line of it;
    /// [`Self::slide_off`] does the rest.
    // C: do_wear.c glibr
    pub(crate) fn glibr(&mut self, events: &mut Vec<GameEvent>) -> Slips {
        let mut slips = Slips {
            weapons: true,
            ..Slips::default()
        };
        let uwep = self.uwep();
        // a two-handed weapon welded to the ring's hand is in the way
        let two_welded = self.welded(uwep) && self.bimanual(uwep);
        let hands = [
            (self.worn.uleft, self.lefty()),
            (self.worn.uright, !self.lefty()),
        ];
        let limbless = self.youmonst_data().is_some_and(nolimbs);
        if self.worn.uarmg.is_some() || limbless {
            return slips;
        }
        for (ring, main_hand) in hands {
            slips.rings.extend(
                ring.filter(|&r| {
                    self.arena.items[r].buc != Buc::Cursed && !(two_welded && main_hand)
                }),
            );
        }
        if slips.rings.is_empty() {
            return slips;
        }
        let both = slips.rings.len() == 2;
        let fingers = match both {
            true => self.fingers_or_gloves(),
            false => self.body_part(self.player_id, Part::Finger).into(),
        };
        say(
            events,
            &Messages::rings_slip_off(both, &fingers, self.locale),
        );
        slips.also = true;
        slips
    }

    /// The rest of `glibr`. False when the turn stops in it: a question
    /// waits, or the hero is gone.
    // C: do_wear.c glibr
    pub(crate) fn slide_off(
        &mut self,
        mut slips: Slips,
        wtcap: EncumbranceTier,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        loop {
            if let Some(ring) = slips.drop.take() {
                self.dropx(ring, events);
                self.moveloop.canned_rub = None; // cmdq_clear
            } else if !slips.rings.is_empty() {
                let ring = slips.rings.remove(0);
                self.ring_off(ring, events);
                slips.drop = Some(ring);
            } else if std::mem::take(&mut slips.weapons) {
                self.weapons_slip(slips.also, events);
            } else {
                return true;
            }
            let rest = slips.clone();
            if self.hero_gone() || self.turn_stops(TurnStage::Slips { rest, wtcap }) {
                return false;
            }
        }
    }

    /// `glibr`'s weapons: the second of two, then the one she wields.
    // C: do_wear.c glibr
    fn weapons_slip(&mut self, mut also: bool, events: &mut Vec<GameEvent>) {
        let mut otherwep = None;
        if let Some(otmp) = self.worn.uswapwep.filter(|_| self.worn.twoweap()) {
            let kind = self.slipping_kind(otmp);
            let shown = match self.arena.items[otmp].quantity > 1 {
                true => makeplural(&kind),
                false => kind,
            };
            self.say_slips(
                otmp,
                "Your",
                &shown,
                (also, Some(self.hand_side(false))),
                events,
            );
            otherwep = Some(shown);
            also = true;
            self.setworn_said(None, WornMask::W_SWAPWEP, events); // clears u.twoweap
            self.lets_slip(otmp, events);
        }
        let Some(otmp) = self.uwep() else { return };
        if self.otyp(otmp) == Some(K::AKLYS) || self.welded(Some(otmp)) {
            return;
        }
        let which =
            (otherwep.is_some() && !self.bimanual(Some(otmp))).then(|| self.hand_side(true));
        self.wielded_slips(otmp, otherwep.as_deref(), (also, which), events);
        self.setuwep(None, events);
        self.lets_slip(otmp, events);
    }

    /// `glibr`'s line of what she wields.
    // C: do_wear.c glibr
    fn wielded_slips(
        &mut self,
        otmp: ItemId,
        otherwep: Option<&str>,
        how: (bool, Option<RingHand>),
        events: &mut Vec<GameEvent>,
    ) {
        let mut thiswep = self.slipping_kind(otmp);
        // nice wording if both weapons are the same type
        let other = otherwep.is_some_and(|o| makesingular(o) == thiswep);
        let savequan = self.arena.items[otmp].quantity;
        if savequan > 1 {
            // not "your foods slip": otense is fooled too
            match thiswep.as_str() {
                "food" => self.arena.items[otmp].quantity = 1,
                _ => thiswep = makeplural(&thiswep),
            }
        }
        let your = match (thiswep.starts_with("corpse"), other) {
            (true, false) => "The",
            (true, true) => "The other",
            (false, false) => "Your",
            (false, true) => "Your other",
        };
        self.say_slips(otmp, your, &thiswep, how, events);
        self.arena.items[otmp].quantity = savequan;
    }

    /// "Your dagger slips from your left hand."
    fn say_slips(
        &mut self,
        otmp: ItemId,
        your: &str,
        kind: &str,
        (also, which): (bool, Option<RingHand>),
        events: &mut Vec<GameEvent>,
    ) {
        let mut hand = self.body_part(self.player_id, Part::Hand).to_string();
        if self.bimanual(Some(otmp)) {
            hand = makeplural(&hand);
        }
        let what = match self.locale {
            Locale::En => format!("{your} {kind}"),
            Locale::Uk => self.doname(otmp),
        };
        let slipping = Slipping {
            what: &what,
            also,
            slip: &otense(self.is_plural(otmp), "slip"),
            which,
            hand: &hand,
        };
        say(events, &Messages::slips_from_hand(&slipping, self.locale));
    }

    /// `is_sword(otmp) ? c_sword : weapon_descr(otmp)`.
    fn slipping_kind(&self, otmp: ItemId) -> String {
        match self.weapon_obj(otmp) {
            Some(_) if self.is_sword(Some(otmp)) => "sword".into(),
            Some(obj) => self.weapon_descr(&obj),
            None => String::new(),
        }
    }

    /// The hand she wields with, or the other one.
    fn hand_side(&self, main: bool) -> RingHand {
        match self.lefty() == main {
            true => RingHand::Left,
            false => RingHand::Right,
        }
    }

    /// `glibr` of a weapon out of its slot: it drops if it can.
    fn lets_slip(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        self.moveloop.canned_rub = None; // cmdq_clear
        if self.canletgo(otmp, "", events) {
            self.dropx(otmp, events);
        }
    }
}
