//! A drink from a sink, a sink that breaks and one that backs up
//! (fountain.c).

use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_i18n::{BackUp, Messages, SinkLine as Line, Tap};
use nethacked_types::{Coord, ItemClass, Tile};

use crate::end::{more_experienced, Killer};
use crate::events::GameEvent;
use crate::monmove::lined::M_SEEN_FIRE;
use crate::polyself::POLY_NOFLAGS;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};
use crate::Attr;

impl SimulationWorld {
    /// C `breaksink(x, y)`: the sink becomes a fountain, already looted.
    // C: fountain.c breaksink
    pub(crate) fn breaksink(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        if self.cansee(at) || at == self.hero_coord() {
            say(events, Line::PipesBreak.text(self.locale));
        }
        let fountain = Tile::Fountain {
            looted: true,
            warned: false,
            blessed: false,
        };
        self.set_levltyp(at, fountain);
    }

    /// C `drinksink()`: the hero quaffs from the sink she stands on.
    // C: fountain.c drinksink
    pub(crate) fn drinksink(&mut self, events: &mut Vec<GameEvent>) {
        if self.levitation() {
            self.floating_above("sink", events);
            return;
        }
        let (loc, here) = (self.locale, self.hero_coord());
        match self.rn2(20) {
            0 => say(events, Messages::sip_of(Tap::VeryCold, loc)),
            1 => say(events, Messages::sip_of(Tap::VeryWarm, loc)),
            2 => self.scalding_sip(events),
            3 => self.rat_in_the_sink(events),
            4 => self.potion_from_faucet(events),
            5 if !self.sink_ring_found(here) => {
                say(events, Line::FindRing.text(loc));
                self.ring_from_sink(here);
                self.exercise(Attr::Wis, true, events);
            }
            5 => say(events, Line::BacksUp.text(loc)),
            6 => self.breaksink(here, events),
            7 => {
                say(events, Line::OwnWill.text(loc));
                let gone = self.species_gone(M::WATER_ELEMENTAL);
                if gone || self.makes_from_water(M::WATER_ELEMENTAL, events).is_none() {
                    say(events, Line::QuietsDown.text(loc));
                }
            }
            8 => {
                say(events, Line::Awful.text(loc));
                more_experienced(&mut self.progress, 1, 0);
                self.newexplevel(events);
            }
            9 => {
                say(events, Line::Sewage.text(loc));
                let num = self.rn1((30 - self.acurr(Attr::Con)) as u32, 11);
                self.more_hungry(num, events);
                // not modelled: vomit (M7)
            }
            10 => {
                say(events, Line::ToxicWastes.text(loc));
                if !self.unchanging() {
                    say(events, Line::Metamorphosis.text(loc));
                    self.polyself(POLY_NOFLAGS, events);
                }
            }
            n @ (11 | 12) => {
                if let Some(you_hear) = self.you_hear() {
                    say(events, &Messages::sink_heard(you_hear, n == 12, loc));
                }
            }
            13 => {
                say(events, Line::Stench.text(loc));
                self.create_gas_cloud(here, 1, 4, events);
            }
            19 if self.hallucination() => say(events, Line::HandOops.text(loc)),
            _ => {
                let tap = self.any_tap();
                say(events, Messages::sip_of(tap, loc));
            }
        }
    }

    /// `rn2(3) ? (rn2(2) ? "cold" : "warm") : "hot"`.
    // C: part of `drinksink` (fountain.c)
    fn any_tap(&mut self) -> Tap {
        match self.rn2(3) != 0 {
            true if self.rn2(2) != 0 => Tap::Cold,
            true => Tap::Warm,
            false => Tap::Hot,
        }
    }

    /// Boiling water burns: it counts as fire damage.
    // C: part of `drinksink` (fountain.c)
    fn scalding_sip(&mut self, events: &mut Vec<GameEvent>) {
        say(events, Messages::sip_of(Tap::Scalding, self.locale));
        if self.fire_resistance() {
            say(events, Line::Quite.text(self.locale));
            self.monstseesu(M_SEEN_FIRE);
        } else {
            let dmg = self.rnd(6) as i32;
            if !self.losehp(dmg, Killer::by("sipping boiling water"), events) {
                self.monstunseesu(M_SEEN_FIRE);
            }
        }
    }

    /// A sewer rat, unless the species is gone.
    // C: part of `drinksink` (fountain.c)
    fn rat_in_the_sink(&mut self, events: &mut Vec<GameEvent>) {
        if self.species_gone(M::SEWER_RAT) {
            say(events, Line::Dirty.text(self.locale));
        } else if let Some(rat) = self.makes_from_water(M::SEWER_RAT, events) {
            let seen = !self.blind() && self.canspotmon(&self.arena.actors[rat]);
            let view = seen.then(|| self.monster_view(rat));
            say(
                events,
                &Messages::eek_in_the_sink(view.as_ref(), self.locale),
            );
        }
    }

    /// A potion of any kind but water runs from the faucet, and she drinks it.
    // not modelled: obj->fromsink, by which docall asks of "a stream of ...
    // fluid" and the potion of sickness kills by "contaminated tap water" (M7)
    // C: part of `drinksink` (fountain.c)
    fn potion_from_faucet(&mut self, events: &mut Vec<GameEvent>) {
        let otmp = loop {
            let otmp = self.mkobj(Some(ItemClass::Potion), false);
            if self.otyp(otmp) != Some(K::POT_WATER) {
                break otmp;
            }
            // reject water and try again
            self.obfree(otmp);
        };
        self.unbless(otmp);
        self.uncurse(otmp);
        let blind = self.blind();
        let look = self.otyp(otmp).and_then(|otyp| self.oc_descr(otyp));
        let line = Messages::liquid_from_faucet(look.filter(|_| !blind), self.locale);
        say(events, &line);
        if !blind && !self.hallucination() {
            self.observe_object(otmp);
        }
        let drunk = self.arena.items[otmp].clone();
        self.dopotion(&drunk, events);
        self.obfree(otmp);
    }

    /// C `levl[x][y].looted & S_LRING`: the ring of the sink is found.
    pub(super) fn sink_ring_found(&self, at: Coord) -> bool {
        matches!(self.level.get_tile(at), Tile::Sink { ring: true, .. })
    }

    /// The ring lost in the sink comes up, once per sink.
    fn ring_from_sink(&mut self, at: Coord) {
        self.mkobj_at(Some(ItemClass::Ring), at, true);
        if let Tile::Sink { ring, .. } = self.level.get_tile_mut(at) {
            *ring = true;
        }
    }

    /// C `sink_backs_up(x, y)`: find a ring in a sink.
    // C: fountain.c sink_backs_up
    pub(crate) fn sink_backs_up(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let (blind, deaf) = (self.blind(), self.deaf());
        let what = match (blind, deaf) {
            (false, _) => BackUp::Seen,
            (true, false) => BackUp::Heard,
            (true, true) => BackUp::Felt(self.body_part(self.player_id, Part::Face)),
        };
        say(events, &Messages::sink_backs_up(deaf, what, self.locale));
        if !self.sink_ring_found(at) {
            if !blind {
                say(events, &Messages::ring_shining(self.you_see(), self.locale));
            }
            self.ring_from_sink(at);
            self.exercise(Attr::Dex, true, events);
            self.exercise(Attr::Wis, true, events); // a discovery!
        }
    }
}
