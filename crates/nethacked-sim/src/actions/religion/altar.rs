//! Sacrifices that change an altar or her god (pray.c `offer_different_alignment_altar`,
//! `sacrifice_your_race`).

use nethacked_arena::ItemId;
use nethacked_core::alignlim;
use nethacked_data::mondata::is_demon;
use nethacked_i18n::monnam::{a_monnam, unseen_monster};
use nethacked_i18n::{Messages, OfferLine, Rite, WrathLine};
use nethacked_types::{Alignment, Tile};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::gods::{AlignChange, A_CURRENT, A_ORIGINAL};
use crate::helpless::MultiReason;
use crate::makemon::STRAT_APPEARMSG;
use crate::minion::sgn;
use crate::mon_types::MmFlags;
use crate::priest::amask2align;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    fn rite(&self, god: Alignment, what: Rite, events: &mut Vec<GameEvent>) {
        let god = self.align_gname(Some(god));
        say(events, &Messages::rite(&god, what, self.locale));
    }

    /// C `offer_different_alignment_altar(otmp, altaralign)`: the altar takes her god, or she
    /// takes the altar's.
    // C: pray.c offer_different_alignment_altar
    pub(super) fn offer_different_alignment_altar(
        &mut self,
        otmp: ItemId,
        altaralign: Alignment,
        events: &mut Vec<GameEvent>,
    ) {
        let moloch = altaralign == Alignment::Unaligned;
        // an unaligned altar in Gehennom will always elicit rejection
        if self.alignment_record < 0 || (moloch && self.inhell()) {
            let base = self.gods.ualignbase;
            if base[A_CURRENT] == base[A_ORIGINAL] && !moloch {
                self.convert_hero(otmp, altaralign, events);
            } else {
                self.reject_sacrifice(altaralign, events);
            }
            return;
        }
        self.consume_offering(otmp, events);
        let ours = self.hero_alignment();
        let (u_gname, a_gname) = (
            self.align_gname(Some(ours)),
            self.align_gname(Some(altaralign)),
        );
        say(
            events,
            &Messages::sense_a_conflict(&u_gname, &a_gname, self.locale),
        );
        if self.rn2(8 + self.hero_level()) > 5 {
            self.convert_altar(ours, altaralign, events);
        } else {
            self.rite(ours, Rite::PowerShrinks, events);
            self.change_luck(-1);
            self.exercise(Attr::Wis, false, events);
            self.other_god_strikes(altaralign, (7, 8), events);
        }
    }

    // C: part of `offer_different_alignment_altar` (pray.c)
    fn convert_hero(&mut self, otmp: ItemId, altaralign: Alignment, events: &mut Vec<GameEvent>) {
        self.rite(self.hero_alignment(), Rite::Angry, events);
        self.consume_offering(otmp, events);
        self.rite(altaralign, Rite::Accepts, events);
        self.uchangealign(altaralign, AlignChange::Convert, events);
        // beware, conversion is costly
        self.change_luck(-3);
        self.gods.ublesscnt += 300;
    }

    // C: part of `offer_different_alignment_altar` (pray.c)
    fn reject_sacrifice(&mut self, altaralign: Alignment, events: &mut Vec<GameEvent>) {
        self.gods.ugangr += 3;
        self.adjalign_now(-5);
        self.rite(altaralign, Rite::Rejects, events);
        let words = WrathLine::SufferInfidel.text(self.locale);
        self.godvoice(altaralign, Some(words), events);
        self.change_luck(-5);
        self.adjattrib_into(Attr::Wis, -2, 1, events);
        if !self.inhell() {
            self.angrygods(self.hero_alignment(), events);
        }
    }

    // not modelled: hcolor's random color of a hallucination (display RNG, M8)
    // C: part of `offer_different_alignment_altar` (pray.c)
    fn convert_altar(
        &mut self,
        ours: Alignment,
        altaralign: Alignment,
        events: &mut Vec<GameEvent>,
    ) {
        self.rite(ours, Rite::PowerGrows, events);
        self.exercise(Attr::Wis, true, events);
        self.change_luck(1);
        if let Tile::Altar { align, sanctum, .. } = self.level.get_tile_mut(self.hero_coord()) {
            (*align, *sanctum) = (ours, false); // a shrine stays one
        }
        if !self.blind() {
            say(events, Messages::altar_glows(ours, self.locale));
        }
        self.other_god_strikes(altaralign, (3, 4), events);
        // anger priest; test handles bones files
        let room = self.temple_occupied(&self.hero_rooms.urooms);
        let priest = self.findpriest(room);
        if priest.is_some_and(|p| !self.p_coaligned(&self.arena.actors[p])) {
            self.angry_priest(events);
        }
    }

    /// The altar's god sends a minion at a hero too true to her own: `rnd` of her record is above
    /// `part` of the limit.
    // C: part of `offer_different_alignment_altar` (pray.c)
    fn other_god_strikes(
        &mut self,
        altaralign: Alignment,
        part: (i32, i32),
        events: &mut Vec<GameEvent>,
    ) {
        let limit = part.0 * alignlim(self.scheduler.turn) / part.1;
        if self.rnl(self.hero_level()) > 6
            && self.alignment_record > 0
            && self.rnd(self.alignment_record as u32) as i32 > limit
        {
            self.summon_minion(amask2align(altaralign) as i8, true, events);
        }
    }

    /// C `sacrifice_your_race(otmp, highaltar, altaralign)`.
    // C: pray.c sacrifice_your_race
    pub(super) fn sacrifice_your_race(
        &mut self,
        otmp: ItemId,
        highaltar: bool,
        altaralign: Alignment,
        events: &mut Vec<GameEvent>,
    ) {
        let chaotic = self.hero_alignment() == Alignment::Chaotic;
        if self.youmonst_data().is_some_and(is_demon) {
            self.offer_line(OfferLine::SatisfyingIdea, events);
            self.exercise(Attr::Wis, true, events);
        } else if !chaotic {
            self.offer_line(OfferLine::InfamousOffense, events);
            self.exercise(Attr::Wis, false, events);
        }
        if highaltar && (altaralign != Alignment::Chaotic || !chaotic) {
            self.desecrate_altar(highaltar, amask2align(altaralign) as i8, events);
            return;
        }
        match altaralign {
            Alignment::Chaotic | Alignment::Unaligned => {
                self.blood_brings_demon(altaralign, events);
            }
            _ => self.stain_altar(events),
        }
        if chaotic {
            self.adjalign_now(5);
        } else {
            self.adjalign_now(-5);
            self.gods.ugangr += 3;
            self.adjattrib_into(Attr::Wis, -1, 1, events);
            if !self.inhell() {
                self.angrygods(self.hero_alignment(), events);
            }
            if self.ending.game.is_some() {
                return;
            }
            self.change_luck(-5);
        }
        self.use_offering(otmp, events);
    }

    /// Curse the lawful or neutral altar.
    // C: part of `sacrifice_your_race` (pray.c)
    fn stain_altar(&mut self, events: &mut Vec<GameEvent>) {
        let race = self.stats().1.adjective;
        say(events, &Messages::altar_is_stained(race, self.locale));
        let chaos = Tile::Altar {
            align: Alignment::Chaotic,
            shrine: false,
            sanctum: false,
        };
        self.level.set_tile(self.hero_coord(), chaos);
        self.angry_priest(events);
    }

    /// A sacrifice of her own race on a chaotic or unaligned altar is demon summoning.
    // not modelled: hcolor's random color of a hallucination (display RNG, M8)
    // C: part of `sacrifice_your_race` (pray.c)
    fn blood_brings_demon(&mut self, altaralign: Alignment, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        let demonless =
            if altaralign == Alignment::Chaotic && self.hero_alignment() != Alignment::Chaotic {
                self.offer_line(OfferLine::BloodFloodsAltar, events);
                self.level.set_tile(here, Tile::Room);
                self.angry_priest(events);
                OfferLine::CloudDissipates
            } else {
                // either you're chaotic or altar is Moloch's or both
                self.offer_line(OfferLine::BloodCoversAltar, events);
                let moloch = altaralign == Alignment::Unaligned;
                self.change_luck(if moloch { -2 } else { 2 });
                OfferLine::BloodCoagulates
            };
        let lord = self.dlord(amask2align(altaralign) as i8);
        let demon = lord.and_then(|m| self.makemon(Some(m), Some(here), MmFlags::NOMSG, events));
        let Some(demon) = demon else {
            self.offer_line(demonless, events);
            return;
        };
        let view = self.monster_view(demon);
        if a_monnam(&view, self.locale) != unseen_monster(self.locale) {
            self.arena.actors[demon].mon.mstrategy &= !STRAT_APPEARMSG;
        }
        say(events, &Messages::have_summoned(&view, self.locale));
        let theirs = self.mdat(demon).map_or(0, |d| sgn(d.maligntyp));
        if amask2align(self.hero_alignment()).signum() == i32::from(theirs) {
            self.arena.actors[demon].is_peaceful = true;
        }
        self.offer_line(OfferLine::Terrified, events);
        self.nomul_wake(3, true);
        self.moveloop.multi_reason = Some(MultiReason::TerrifiedOfDemon);
    }
}
