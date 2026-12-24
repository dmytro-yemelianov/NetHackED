//! `#offer` (C pray.c `dosacrifice`): what is offered, the Amulet of Yendor on a high altar, which
//! ends the game, and the imitation.

use nethacked_arena::ItemId;
use nethacked_core::{energy::NORMAL_SPEED, Reply};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::grammar::s_suffix;
use nethacked_i18n::objnam::{ansimpleoname, doname};
use nethacked_i18n::{Messages, OfferLine, SmokeColor, TooSoon};
use nethacked_types::{Alignment, ItemClass};

use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::priest::amask2align;
use crate::question::MagicAsk;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `dosacrifice()` of the `idx`th of her things.
    // C: pray.c dosacrifice
    pub(crate) fn handle_sacrifice(&mut self, idx: usize) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(altar) = self.altar_for_rite(&mut events) else {
            return events;
        };
        let Some(&otmp) = self.invent().get(idx) else {
            say(&mut events, Messages::never_mind(self.locale));
            return events;
        };
        match (self.arena.items[otmp].class, self.otyp(otmp)) {
            (ItemClass::Amulet, _) | (_, Some(K::CORPSE)) => {
                self.sacrifice(otmp, altar, &mut events);
            }
            (ItemClass::Food, _) => self.offer_line(OfferLine::CannotSacrificeThat, &mut events),
            _ => say(
                &mut events,
                &Messages::silly_thing("sacrifice", self.locale),
            ),
        }
        events
    }

    /// C `dosacrifice()` of what lies on the altar: `floorfood("sacrifice", 1)` asks of each
    /// corpse.
    // C: pray.c dosacrifice
    pub(crate) fn offer_here(&mut self, menu_requested: bool, events: &mut Vec<GameEvent>) {
        if self.altar_for_rite(events).is_some() {
            // an altar is never under water, so C's test of it says nothing here
            match menu_requested || !self.can_reach_floor(true) {
                true => self.nothing_to_offer(false, events),
                false => self.ask_offering(None, events),
            }
        }
    }

    /// The altar she can perform the rite on: its god, and whether it is a high altar.
    // C: part of `dosacrifice` (pray.c)
    fn altar_for_rite(&self, events: &mut Vec<GameEvent>) -> Option<(Alignment, bool)> {
        let altar = self.level.get_tile(self.hero_coord()).altar_of();
        let altar = altar.filter(|_| self.engulfer().is_none());
        let t = &self.hero.afflictions.transient;
        if altar.is_none() {
            let over = self.levitation() || self.flying();
            say(events, Messages::not_at_an_altar(over, self.locale));
        } else if t.confused > 0 || t.stunned > 0 {
            say(events, Messages::too_impaired_for_rite(self.locale));
            return None;
        }
        altar
    }

    /// The rest of `dosacrifice`, once `otmp` is chosen; it takes the move.
    // C: part of `dosacrifice` (pray.c)
    fn sacrifice(
        &mut self,
        otmp: ItemId,
        (altaralign, highaltar): (Alignment, bool),
        events: &mut Vec<GameEvent>,
    ) {
        match self.otyp(otmp) {
            Some(K::AMULET_OF_YENDOR) if highaltar => {
                self.offer_real_amulet(otmp, altaralign, events);
            }
            Some(K::AMULET_OF_YENDOR) => self.offer_too_soon(altaralign, events),
            Some(K::FAKE_AMULET_OF_YENDOR) => {
                self.offer_fake_amulet(otmp, highaltar, altaralign, events);
            }
            Some(K::CORPSE) => self.offer_corpse(otmp, highaltar, altaralign, events),
            _ => say(events, Messages::nothing_happens(self.locale)),
        }
        self.scheduler.hero_act(NORMAL_SPEED);
    }

    /// "There is a corpse here; sacrifice it?", of the next corpse after `after`.
    // C: part of `floorfood` (eat.c)
    fn ask_offering(&mut self, after: Option<ItemId>, events: &mut Vec<GameEvent>) {
        let pile = self.arena.items_at_floor(self.hero_coord());
        let from = after.map_or(0, |a| {
            let at = pile.iter().position(|o| *o == a);
            at.map_or(pile.len(), |i| i + 1)
        });
        let mut rest = pile[from..].iter().copied();
        let Some(corpse) = rest.find(|o| self.otyp(*o) == Some(K::CORPSE)) else {
            self.nothing_to_offer(after.is_some(), events);
            return;
        };
        // blind and without gloves, she feels a cockatrice before she is asked
        if self.will_feel_cockatrice(corpse, false) {
            self.feel_cockatrice(corpse, false, events);
            return;
        }
        let one = self.arena.items[corpse].quantity == 1;
        let [before, after] = Messages::sacrifice_it(one, self.locale);
        let last = if one { "something" } else { "things" };
        let alt = Some(&ansimpleoname as _);
        let prompt = self.safe_qbuf_observe(before, after, corpse, &doname, alt, last);
        self.ask_magic(MagicAsk::Offer { corpse }, prompt, Vec::new());
    }

    /// Her answer of the corpse: yes, no (the next one), or quit.
    // C: part of `floorfood` (eat.c)
    pub(crate) fn answer_offer(
        &mut self,
        corpse: ItemId,
        reply: &Reply,
        events: &mut Vec<GameEvent>,
    ) {
        match reply {
            Reply::Yes => {
                if let Some(altar) = self.altar_for_rite(events) {
                    self.sacrifice(corpse, altar, events);
                }
            }
            Reply::No => self.ask_offering(Some(corpse), events),
            _ => {}
        }
    }

    /// `getobj("sacrifice", offer_ok)` of a hero without an offering; `other` is C's
    /// `getobj_else`. With one, the client names it (`ActionAst::Sacrifice`).
    // C: part of `floorfood` (eat.c)
    fn nothing_to_offer(&mut self, other: bool, events: &mut Vec<GameEvent>) {
        let fits = |o: &ItemId| {
            let otyp = self.otyp(*o);
            matches!(
                otyp,
                Some(K::CORPSE | K::AMULET_OF_YENDOR | K::FAKE_AMULET_OF_YENDOR)
            )
        };
        if self.invent().iter().any(fits) {
            return;
        }
        let line = match other {
            true => Messages::nothing_else_to("sacrifice", self.locale),
            false => Messages::nothing_to("sacrifice", self.locale),
        };
        say(events, &line);
    }

    /// An offering of the Amulet before the Astral Plane, on an altar of `altaralign`: she keeps
    /// it.
    // C: pray.c offer_too_soon
    pub(crate) fn offer_too_soon(&mut self, altaralign: Alignment, events: &mut Vec<GameEvent>) {
        if altaralign == Alignment::Unaligned && self.in_hell(self.u_uz()) {
            // she has left Moloch's Sanctum and is getting away with the Amulet
            self.gods_upset(Alignment::Unaligned, events); // Moloch becomes angry
            return;
        }
        let why = if self.hallucination() {
            TooSoon::Hallucinating
        } else if altaralign == self.hero_alignment() {
            TooSoon::OnTrack
        } else {
            TooSoon::Disgrace
        };
        say(events, Messages::offered_too_soon(why, self.locale));
    }

    /// The Amulet of Yendor offered on a high altar of `altaralign`: the final test. Did she win?
    // C: pray.c offer_real_amulet
    pub(crate) fn offer_real_amulet(
        &mut self,
        otmp: ItemId,
        altaralign: Alignment,
        events: &mut Vec<GameEvent>,
    ) {
        if self.uamul() == Some(otmp) {
            self.amulet_off(events);
        }
        self.use_offering(otmp, events); // well, it's gone now
        let a_gname = self.align_gname(Some(altaralign));
        say(events, &Messages::offer_amulet_to(&a_gname, self.locale));
        if altaralign == Alignment::Unaligned {
            self.offered_to_moloch(events);
        } else if altaralign != self.hero_alignment() {
            // the opposing team carries her off on their shoulders
            self.adjalign_now(-99);
            let u_gname = self.align_gname(Some(self.hero_alignment()));
            for line in Messages::other_god_accepts(&a_gname, &u_gname, self.locale) {
                say(events, &line);
            }
            self.smoke_takes_her(SmokeColor::Orange, events);
        } else {
            self.plight.uevent.ascended = true;
            self.adjalign_now(10);
            say(events, Messages::bathed_in_radiance(self.locale));
            let words = Messages::thou_hast_done_well(self.locale);
            self.godvoice(altaralign, Some(words), events);
            say(events, Messages::gift_of_immortality(self.locale));
            let female = self.hero_female();
            say(events, Messages::status_of_demigod(female, self.locale));
            self.ascend(events);
        }
    }

    /// Moloch's high altar at the bottom of Gehennom: he kills her, twice if need be.
    // C: pray.c offer_real_amulet
    fn offered_to_moloch(&mut self, events: &mut Vec<GameEvent>) {
        self.alignment_record = self.alignment_record.min(-99);
        say(events, Messages::bathed_in_darkness(self.locale));
        let u_gname = self.align_gname(Some(self.hero_alignment()));
        for line in Messages::moloch_shrugs(&u_gname, self.locale) {
            say(events, &line);
        }
        let moloch = self.align_gname(None);
        let killer = Killer::by(format!("{} indifference", s_suffix(&moloch)));
        events.extend(self.end_game(EndHow::Died, killer));
        if self.ending.game.is_some() {
            return;
        }
        // life-saved
        say(events, Messages::moloch_snarls(self.locale));
        self.fry_by_god(Alignment::Unaligned, true, events);
        if self.ending.game.is_none() {
            self.smoke_takes_her(SmokeColor::Black, events);
        }
    }

    /// She leaves the dungeon in a cloud of smoke.
    // not modelled: hcolor, another color for a hallucinating hero (M7)
    // C: pray.c offer_real_amulet
    fn smoke_takes_her(&mut self, color: SmokeColor, events: &mut Vec<GameEvent>) {
        say(events, Messages::cloud_of_smoke(color, self.locale));
        events.extend(self.end_game(EndHow::Escaped, Killer::default()));
    }

    /// A god's wrath kills her.
    // C: pray.c fry_by_god
    pub(crate) fn fry_by_god(
        &mut self,
        resp_god: Alignment,
        via_disintegration: bool,
        events: &mut Vec<GameEvent>,
    ) {
        say(
            events,
            Messages::fried_by_god(via_disintegration, self.locale),
        );
        let god = self.align_gname(Some(resp_god));
        let killer = Killer::by(format!("the wrath of {god}"));
        events.extend(self.end_game(EndHow::Died, killer));
    }

    /// A plastic imitation of the Amulet offered. On a low altar, a hero who does not know it for
    /// one gets the hint of the true Amulet.
    // C: pray.c offer_fake_amulet
    pub(crate) fn offer_fake_amulet(
        &mut self,
        otmp: ItemId,
        highaltar: bool,
        altaralign: Alignment,
        events: &mut Vec<GameEvent>,
    ) {
        let known = self.arena.items[otmp].obj.known;
        if !highaltar && !known {
            self.offer_too_soon(altaralign, events);
            return;
        }
        if let Some(hear) = self.you_hear() {
            say(
                events,
                &Messages::hear_nearby_thunderclap(hear, self.locale),
            );
        }
        if !known {
            let hallucinating = self.hallucination();
            say(
                events,
                Messages::realize_mistake(hallucinating, self.locale),
            );
            self.arena.items[otmp].obj.known = true;
            self.change_luck(-1);
            return;
        }
        // don't you dare try to fool the gods
        if self.deaf() {
            say(events, Messages::oh_no(self.locale)); // didn't hear the thunderclap
        }
        self.change_luck(-3);
        self.adjalign_now(-1);
        self.gods.ugangr += 3;
        self.offer_negative_valued(highaltar, altaralign, events);
    }

    /// An offering that angers: the god of the altar, who strikes at a high altar of another
    /// god than hers.
    // C: pray.c offer_negative_valued
    pub(super) fn offer_negative_valued(
        &mut self,
        highaltar: bool,
        altaralign: Alignment,
        events: &mut Vec<GameEvent>,
    ) {
        if altaralign != self.hero_alignment() && highaltar {
            self.desecrate_altar(highaltar, amask2align(altaralign) as i8, events);
        } else {
            self.gods_upset(altaralign, events);
        }
    }
}
