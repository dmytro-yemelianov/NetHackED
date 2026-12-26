//! What drinking a potion leaves C's `dopotion` with, and the potions of
//! invisibility, levitation and acid (C `potion.c` `peffects`).

use nethacked_arena::ItemRecord;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{
    props::intrinsic::{FROMOUTSIDE, I_SPECIAL},
    ItemKindId as K, Prop,
};
use nethacked_i18n::Messages;
use nethacked_types::{Buc, ItemClass, Tile};

use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::trap::parts::Part;
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// What an effect left C's `dopotion` with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Quaffed {
    /// `gp.potion_nothing`: "You have a peculiar feeling for a moment".
    Nothing,
    /// `gp.potion_unkn`, or `strange_feeling`: the type stays unknown.
    Unknown,
    /// The line gives the type away.
    Shown,
    /// C is still inside the effect's question: the answer does the rest.
    Asked,
}

impl SimulationWorld {
    /// Invisibility for a while, or for good; a cursed potion makes her
    /// presence known, and takes the lasting one away.
    // C: potion.c peffect_invisibility
    pub(crate) fn peffect_invisibility(
        &mut self,
        otmp: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> Quaffed {
        let w = self.uprop(Prop::Invis);
        let (hinvis, blocked) = (w.intrinsic, w.blocked != 0);
        // spell cannot penetrate mummy wrapping
        let uarmc = self.worn_in(ArmorSlot::Cloak);
        let wrapping = uarmc.filter(|c| self.otyp(*c) == Some(K::MUMMY_WRAPPING));
        if let Some(uarmc) = wrapping.filter(|_| blocked && otmp.class == ItemClass::Spellbook) {
            let name = self.yname_observe(uarmc);
            let feel = self.you_feel();
            say(events, &Messages::itchy_under(feel, &name, self.locale));
            return Quaffed::Unknown;
        }
        let quaffed = if self.invis() || self.blind() || blocked {
            Quaffed::Nothing
        } else {
            self.self_invis_message(events);
            Quaffed::Shown
        };
        let dice = match otmp.buc {
            Buc::Blessed => 3,
            Buc::Uncursed => 6,
            Buc::Cursed => 9,
        };
        let odds = if hinvis != 0 { 15 } else { 30 };
        if otmp.buc == Buc::Blessed && self.rn2(odds) == 0 {
            self.set_intrinsic(Prop::Invis, FROMOUTSIDE);
        } else {
            let n = self.d(dice, 100) as i32 + 100;
            self.incr_itimeout(Prop::Invis, n);
        }
        // not modelled: newsym (display, M8)
        if otmp.buc == Buc::Cursed {
            say(events, Messages::your_presence_is_known(self.locale));
            self.aggravate(events);
            // temporary invisibility, but no permanent one
            self.clear_intrinsic(Prop::Invis, FROMOUTSIDE);
        }
        quaffed
    }

    /// Levitation: the hero floats for a while, the longer the better the
    /// potion; a cursed one lifts her to the ceiling and lets her down.
    // C: potion.c peffect_levitation
    pub(crate) fn peffect_levitation(
        &mut self,
        otmp: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> Quaffed {
        let blocked = self.uprop(Prop::Levitation).blocked != 0;
        // already levitating, or can't levitate
        let mut quaffed = Quaffed::Nothing;
        if !self.levitation() && !blocked {
            // to ensure proper operation of float_up(); left so that the
            // cursed effect yields "you float down" on the next turn
            self.set_itimeout(Prop::Levitation, 1);
            self.float_up(events);
            quaffed = Quaffed::Shown;
        }
        match otmp.buc {
            Buc::Cursed => {
                self.clear_intrinsic(Prop::Levitation, I_SPECIAL); // can't descend upon demand
                if !blocked {
                    let rose = self.rise_to_the_ceiling(otmp.obj.dknown, events);
                    quaffed = rose.unwrap_or(quaffed); // not nothing after all
                }
                if quaffed == Quaffed::Asked {
                    return quaffed;
                }
            }
            Buc::Blessed => {
                let n = self.rn1(50, 250);
                self.incr_itimeout(Prop::Levitation, n);
                // can descend at will (stop levitating via '>')
                self.set_intrinsic(Prop::Levitation, I_SPECIAL);
            }
            Buc::Uncursed => {
                let n = self.rn1(140, 10);
                self.incr_itimeout(Prop::Levitation, n);
            }
        }
        if self.levitation() && matches!(self.level.get_tile(self.hero_coord()), Tile::Sink { .. })
        {
            self.spoteffects_here(false, events);
        }
        self.float_vs_flight(); // levitating blocks flying
        quaffed
    }

    /// The cursed potion takes the hero up the stairs she is on, or bumps her
    /// head. `None` where the level has no ceiling. `seen` is the potion's
    /// `dknown`.
    // C: potion.c peffect_levitation
    fn rise_to_the_ceiling(&mut self, seen: bool, events: &mut Vec<GameEvent>) -> Option<Quaffed> {
        let here = self.hero_coord();
        if self.stairway_at(here).is_some_and(|s| s.up) {
            return Some(self.doup_by_potion(seen, events));
        }
        if !self.has_ceiling() {
            return None;
        }
        let sides = match self.worn_in(ArmorSlot::Helmet) {
            None => 10,
            Some(uarmh) if !self.hard_helmet(uarmh) => 6,
            Some(_) => 3,
        };
        let dmg = self.rnd(sides) as i32;
        let head = self.body_part(self.player_id, Part::Head);
        let line = Messages::hit_head_on_ceiling(head, self.ceiling(here), self.locale);
        say(events, &line);
        let dmg = maybe_half_phys(dmg, self.half_physical_damage());
        self.losehp(dmg, Killer::by("colliding with the ceiling"), events);
        Some(Quaffed::Shown)
    }

    /// The stairs under a cursed potion. On the first level they lead out of
    /// the dungeon for good, and C asks, once the load lets her climb.
    /// [`Self::answer_climb`] goes on from there. The potion takes the time,
    /// not the stairs.
    // C: do.c doup
    fn doup_by_potion(&mut self, seen: bool, events: &mut Vec<GameEvent>) -> Quaffed {
        let energy = self.scheduler.hero_energy;
        let mut quaffed = Quaffed::Shown;
        if self.u_rooted(events) {
            return quaffed;
        }
        if !self.on_first_level() {
            events.extend(self.handle_ascend());
        } else if !self.doup_too_heavy(events) {
            self.ask_climb(Some(seen));
            quaffed = Quaffed::Asked;
        }
        self.scheduler.hero_energy = energy;
        quaffed
    }

    /// `peffect_acid`: it burns, and cures stoning. The type stays unknown:
    /// holy and unholy water can burn like acid too.
    // C: potion.c peffect_acid
    pub(crate) fn peffect_acid(&mut self, buc: Buc, events: &mut Vec<GameEvent>) {
        let (halluc, loc) = (self.hallucination(), self.locale);
        if self.acid_resistance() {
            say(events, Messages::acid_tastes(halluc, loc));
        } else {
            say(events, Messages::acid_burns(buc, loc));
            let (n, sides) = match buc {
                Buc::Blessed => (1, 4),
                Buc::Uncursed => (1, 8),
                Buc::Cursed => (2, 8),
            };
            let dmg = self.d(n, sides) as i32;
            self.losehp(
                maybe_half_phys(dmg, self.half_physical_damage()),
                Killer::an("potion of acid"),
                events,
            );
            self.exercise(Attr::Con, false, events);
        }
        if self.hero.afflictions.petrification.is_some() {
            self.fix_petrification(events);
        }
    }

    /// C `fix_petrification()`: she is no longer turning to stone.
    // C: eat.c fix_petrification
    pub(crate) fn fix_petrification(&mut self, events: &mut Vec<GameEvent>) {
        let fine = self.acurr(Attr::Cha) > 15;
        let line = Messages::no_longer_stoned(self.hallucination(), fine, self.locale);
        self.make_stoned(0, Some(line), 0, None, events);
    }
}
