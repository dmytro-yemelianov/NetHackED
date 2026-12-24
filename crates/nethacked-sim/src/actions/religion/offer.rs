//! `#offer` (C pray.c `dosacrifice`): the Amulet of Yendor on a high altar, which ends the game,
//! and the imitation; a corpse goes the engine's own way until M7.

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::religion::resolve_sacrifice;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::grammar::s_suffix;
use nethacked_i18n::{Messages, SmokeColor, TooSoon};
use nethacked_types::{Alignment, SacrificeResult};

use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The hero offers the `idx`th of her things on the altar she stands on.
    // not modelled: floorfood's corpse on the altar itself (M7)
    // C: pray.c dosacrifice
    pub(crate) fn handle_sacrifice(&mut self, idx: usize) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let altar = self.level.get_tile(self.hero_coord()).altar_of();
        let Some((altaralign, highaltar)) = altar.filter(|_| self.engulfer().is_none()) else {
            say(&mut events, Messages::no_altar(self.locale));
            return events;
        };
        let t = &self.hero.afflictions.transient;
        if t.confused > 0 || t.stunned > 0 {
            say(&mut events, Messages::too_impaired_for_rite(self.locale));
            return events;
        }
        let Some(&otmp) = self.invent().get(idx) else {
            say(&mut events, Messages::no_sacrifice_item(self.locale));
            return events;
        };
        match self.otyp(otmp) {
            Some(K::AMULET_OF_YENDOR) if highaltar => {
                self.offer_real_amulet(otmp, altaralign, &mut events);
            }
            Some(K::AMULET_OF_YENDOR) => self.offer_too_soon(altaralign, &mut events),
            Some(K::FAKE_AMULET_OF_YENDOR) => {
                self.offer_fake_amulet(otmp, highaltar, altaralign, &mut events);
            }
            Some(K::CORPSE) if highaltar && altaralign != self.hero_alignment() => {
                // not modelled: offer_corpse on a high altar of another god (M7)
                self.entered_stub("offer_corpse");
            }
            Some(K::CORPSE) => self.offer_other(otmp, altaralign, &mut events),
            _ if highaltar => say(&mut events, Messages::nothing_happens(self.locale)),
            _ => self.offer_other(otmp, altaralign, &mut events),
        }
        self.scheduler.hero_act(NORMAL_SPEED);
        events
    }

    /// An offering of anything but an Amulet.
    // not modelled: offer_corpse, for which only a corpse is an offering (M7)
    // part of C `offer_corpse` (pray.c)
    fn offer_other(&mut self, item_id: ItemId, altaralign: Alignment, events: &mut Vec<GameEvent>) {
        nethacked_core::conducts::record_altar_action(&mut self.conducts);
        let corpse = self.otyp(item_id) == Some(K::CORPSE);
        let item_name = self.cxname_observe(item_id);
        self.useup(item_id);
        let nutrition = if corpse { 250 } else { 100 };
        let ours = self.hero_alignment();
        // the stand-in's piety is the alignment record, until P2
        let record = self.alignment_record;
        let gifts = self.gods.ugifts;
        let (favor, gifts, result) = resolve_sacrifice(record, gifts, ours, altaralign, nutrition);
        self.gods.ugifts = gifts;
        self.adjalign_now((favor - record).max(0));
        match result {
            SacrificeResult::AltarConverted(new_align) => {
                self.convert_altar(self.hero_coord(), new_align);
                let line = Messages::altar_converted(&item_name, new_align, self.locale);
                say(events, &line);
            }
            SacrificeResult::FavorIncreased(fav) => {
                if let Some(p) = self.arena.actors.get_mut(self.player_id) {
                    p.max_hp += 1;
                    p.hp += 1;
                }
                let line = Messages::sacrifice_favor_increased(&item_name, fav, self.locale);
                say(events, &line);
            }
            SacrificeResult::DivineGift(artifact_name) => self.bestow_gift(&artifact_name, events),
        }
    }

    /// An offering of the Amulet before the Astral Plane, on an altar of `altaralign`: she keeps
    /// it.
    // C: pray.c offer_too_soon
    pub(crate) fn offer_too_soon(&mut self, altaralign: Alignment, events: &mut Vec<GameEvent>) {
        if altaralign == Alignment::Unaligned && self.in_hell(self.u_uz()) {
            // she has left Moloch's Sanctum and is getting away with the Amulet
            // not modelled: gods_upset, Moloch becomes angry (M7)
            self.entered_stub("gods_upset");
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
    // not modelled: the Amulet offered from the floor, `useupf` (M7)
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
        self.useup(otmp); // well, it's gone now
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
        self.offer_negative_valued(highaltar, altaralign);
    }

    /// An offering that angers: the god of the altar, who strikes at a high altar of another
    /// god than hers.
    // not modelled: desecrate_altar and gods_upset (M7)
    // C: pray.c offer_negative_valued
    fn offer_negative_valued(&mut self, highaltar: bool, altaralign: Alignment) {
        let theirs = altaralign != self.hero_alignment() && highaltar;
        self.entered_stub(match theirs {
            true => "desecrate_altar",
            false => "gods_upset",
        });
    }
}
