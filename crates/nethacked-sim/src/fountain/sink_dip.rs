//! A dip into a sink (fountain.c `dipsink`), which a potion of polymorph
//! changes (do.c `polymorph_sink`).

use nethacked_arena::ItemId;
use nethacked_data::symbols::cmap::{S_altar, S_fountain, S_grave, S_throne};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{DipLine, Messages, SinkLine as Line};
use nethacked_types::{Alignment, ItemClass, Tile};

use crate::events::GameEvent;
use crate::terrain::damage::ER_NOTHING;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `dipsink(obj)`: `obj` goes under the tap of the sink the hero stands
    /// on, a potion down the drain; `None` is C's `&hands_obj`, her hands.
    // C: fountain.c dipsink
    pub(crate) fn dipsink(&mut self, obj: Option<ItemId>, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        let not_looted_yet = !self.sink_ring_found(here);
        let held = obj.filter(|obj| self.worn.uarmg != Some(*obj));
        if self.rn2(if not_looted_yet { 25 } else { 15 }) == 0 {
            // can't rely on using sink for unlimited scroll blanking; however,
            // since sink will be converted into a fountain, hero can dip again
            self.breaksink(here, events);
            if self.glib() && held.is_none() {
                let line = Messages::slippery(&self.fingers_or_gloves(), true, self.locale);
                say(events, &line);
            }
            return;
        }
        let Some(obj) = held else {
            self.wash_hands(events);
            return;
        };
        let name = self.the_xname_observe(obj);
        if self.arena.items[obj].class != ItemClass::Potion {
            say(events, &Messages::hold_under_tap(&name, self.locale));
            if self.water_damage(Some(obj), None, true, events) == ER_NOTHING {
                say(events, DipLine::Nothing.text(self.locale));
            }
            return;
        }
        // at this point the object must be a potion
        let one_of = self.arena.items[obj].quantity > 1;
        say(
            events,
            &Messages::pour_down_drain(&name, one_of, self.locale),
        );
        if self.potion_down_drain(obj, events) && self.arena.items[obj].obj.dknown {
            self.trycall(obj);
        }
        self.useup(obj);
    }

    /// What a potion does to the sink; whether she may call its type now.
    // C: part of `dipsink` (fountain.c)
    fn potion_down_drain(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let (loc, here) = (self.locale, self.hero_coord());
        let blind = self.blind();
        match self.otyp(obj) {
            Some(K::POT_POLYMORPH) => self.polymorph_sink(events),
            Some(K::POT_OIL) if !blind => say(events, Line::OilyFilm.text(loc)),
            // acts like a drain cleaner product
            Some(K::POT_ACID) if !blind => say(events, Line::LessClogged.text(loc)),
            Some(K::POT_ACID) if !self.deaf() => {
                if let Some(you_hear) = self.you_hear() {
                    say(events, &Messages::sucking_sound(you_hear, loc));
                }
            }
            Some(K::POT_LEVITATION) => self.sink_backs_up(here, events),
            Some(K::POT_OBJECT_DETECTION) if !self.sink_ring_found(here) => {
                say(events, Line::SenseRing.text(loc));
            }
            // potions with no potionbreathe() effects, plus water
            Some(
                K::POT_OIL
                | K::POT_ACID
                | K::POT_OBJECT_DETECTION
                | K::POT_GAIN_LEVEL
                | K::POT_GAIN_ENERGY
                | K::POT_MONSTER_DETECTION
                | K::POT_FRUIT_JUICE
                | K::POT_WATER,
            ) => {
                say(events, DipLine::Nothing.text(loc));
                return false;
            }
            _ => {
                // she can feel the vapor on her skin
                say(events, Line::VaporRises.text(loc));
                // calls the potion or makes it known as appropriate
                if self.takes_vapors() {
                    self.potionbreathe(obj, events);
                }
                return false;
            }
        }
        true
    }

    /// C `polymorph_sink()`: the sink under the hero becomes a fountain, a
    /// throne, an altar or a grave.
    // C: do.c polymorph_sink
    pub(crate) fn polymorph_sink(&mut self, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        let Tile::Sink {
            pudding,
            dishwasher,
            ring,
        } = *self.level.get_tile(here)
        else {
            return;
        };
        let looted = pudding || dishwasher || ring;
        let sym = match self.rn2(4) {
            1 => {
                self.set_levltyp(here, Tile::Throne { looted });
                S_throne
            }
            2 => {
                let align = [Alignment::Chaotic, Alignment::Neutral, Alignment::Lawful]
                    [self.rn2(3) as usize];
                // C: AM_NONE
                let align = match self.inhell() && self.rn2(3) != 0 {
                    true => Alignment::Unaligned,
                    false => align,
                };
                self.set_levltyp(here, Tile::altar(align));
                S_altar
            }
            3 => {
                self.set_levltyp(here, Tile::Room);
                self.make_grave(here, None);
                S_grave
            }
            _ => {
                let fountain = Tile::Fountain {
                    looted,
                    warned: false,
                    blessed: false,
                };
                self.set_levltyp(here, fountain);
                S_fountain
            }
        };
        // even if blind; she does not levitate, so she can feel the outcome
        let line = match self.level.get_tile(here) {
            Tile::Room => Line::Vanishes.text(self.locale).into(),
            _ => {
                let what = nethacked_data::symbols::MAP_SYMS[sym].explain;
                Messages::sink_transforms(what, self.locale)
            }
        };
        say(events, &line);
    }
}
