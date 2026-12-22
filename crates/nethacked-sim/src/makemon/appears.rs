//! The line of a new monster the hero sees, "A jackal suddenly appears next
//! to you!" (makemon.c:1476-1505).

use nethacked_arena::{ActorId, MApType};
use nethacked_data::symbols::MAP_SYMS;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId, ObjIdx};
use nethacked_i18n::{an, monnam, t_explain, Messages, Near};
use nethacked_types::{ItemClass, Locale, BOLT_LIM};

use super::Birth;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// Tells the hero of the new monster, and lets a threat interrupt her.
    // C: makemon.c makemon
    pub(super) fn appears(&mut self, birth: &Birth, events: &mut Vec<GameEvent>) {
        if self.in_mklev {
            return;
        }
        self.shows_up(birth.mon);
        if !birth.mmflags.contains(MmFlags::NOMSG) {
            if let Some(text) = self.appears_line(birth) {
                self.norep(events, &text);
            }
        }
        if self.moveloop.occupation.is_some() {
            self.dochugw(birth.mon, false, events);
        }
    }

    /// C `newsym` at its square: shown on the map as itself, it has been seen;
    /// a cloud of gas may hide it.
    // C: display.c newsym, display_monster
    pub(crate) fn shows_up(&mut self, mon: ActorId) {
        let m = &self.arena.actors[mon];
        if self.cansee(m.coord) && self.shown_region(m.coord).is_some() {
            return;
        }
        let itself = m.mon.m_ap_type == MApType::Nothing
            || self.protection_from_shape_changers()
            || self.sensemon(m);
        if itself && self.canspotmon(m) {
            self.arena.actors[mon].mon.meverseen = true;
        }
    }

    /// The line, if she sees or senses the monster.
    // C: makemon.c makemon
    fn appears_line(&mut self, birth: &Birth) -> Option<String> {
        let m = &self.arena.actors[birth.mon];
        let (at, shape) = (m.coord, m.mon.m_ap_type);
        let itself = matches!(shape, MApType::Nothing | MApType::Monster);
        let seen = self.canseemon(m);
        let (what, plural) = if (seen && itself) || self.sensemon(m) {
            (
                monnam::a_monnam(&self.monster_view(birth.mon), self.locale),
                false,
            )
        } else if seen {
            self.disguise_plural(birth.mon)
        } else {
            return None;
        };
        let exclaim = !birth.mmflags.contains(MmFlags::NOEXCLAM) || shape == MApType::Monster;
        let distu = dist2(at, self.hero_coord());
        let near = match distu {
            ..=2 => Near::NextToYou,
            d if d <= i64::from(BOLT_LIM * BOLT_LIM) => Near::CloseBy,
            _ => Near::Far,
        };
        Some(Messages::monster_appears(
            &what,
            plural,
            exclaim,
            near,
            self.locale,
        ))
    }

    /// What the furniture or the object that `mon` looks like is called: "a
    /// door", "gold pieces". C makes such an object for its name alone, which
    /// draws its number.
    // C: pager.c mhidden_description, object_from_map
    pub(crate) fn disguise(&mut self, mon: ActorId) -> String {
        self.disguise_plural(mon).0
    }

    /// `disguise` and whether the name is plural ("gold pieces"), for
    /// C's `vtense(what, "appear")` (makemon.c:1495): makemon's
    /// `mhidden_description(mtmp, MHID_ARTICLE | MHID_ALTMON)` (makemon.c:1487).
    // C: part of `mhidden_description` (pager.c)
    pub(crate) fn disguise_plural(&mut self, mon: ActorId) -> (String, bool) {
        let m = &self.arena.actors[mon];
        let (shape, look) = (m.mon.m_ap_type, m.mon.mappearance);
        let locale = self.locale;
        let a = |what: String| match locale {
            Locale::En => an(&what),
            Locale::Uk => what,
        };
        if shape == MApType::Furniture {
            return (a(t_explain(MAP_SYMS[look as usize].explain, locale)), false);
        }
        match self.mimic_object(mon) {
            (name, true, plural) => (a(name), plural),
            (name, false, plural) => (name, plural),
        }
    }

    /// The object that `mon` looks like, made for its name alone, which
    /// draws its number, and seen up close next to the hero: its simple name,
    /// whether it is one, and whether that name is plural. A look of no type
    /// is a "strange object".
    // C: pager.c object_from_map
    pub(crate) fn mimic_object(&mut self, mon: ActorId) -> (String, bool, bool) {
        let m = &self.arena.actors[mon];
        let (at, look, body) = (m.coord, m.mon.mappearance, m.mon.mcorpsenm);
        let Some(kind) = ObjIdx::from_c_otyp(look as u16).and_then(ObjIdx::kind) else {
            self.next_ident();
            return (t_explain("strange object", self.locale), true, false);
        };
        let obj = self.mksobj(kind, false, false);
        if self.oclass(obj) == Some(ItemClass::Coin) {
            self.arena.items[obj].quantity = 2; // to force pluralization
        }
        if let Some(species) = body.filter(|_| kind != K::SLIME_MOLD) {
            let species = self.species_index(MonsterSpeciesId(species as u16));
            self.put_corpsenm(obj, species);
        }
        if at.is_adjacent(self.hero_coord()) && self.observes() {
            self.observe_object(obj);
        }
        if self.arena.items[obj].obj.dknown || self.arena.actors[mon].mon.m_ap_dknown {
            self.arena.actors[mon].mon.m_ap_dknown = true;
            self.observe_object(obj);
        }
        let name = self.simpleonames(obj);
        let (one, plural) = (self.arena.items[obj].quantity == 1, self.is_plural(obj));
        self.dealloc_obj(obj);
        (name, one, plural)
    }

    /// C `Norep(line)`: the line, unless it is the one shown last.
    // C: pline.c Norep
    pub(crate) fn norep(&self, events: &mut Vec<GameEvent>, text: &str) {
        let mut shown = events.iter().rev().chain(self.event_log.iter().rev());
        let last = shown.find_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text),
            _ => None,
        });
        if last.is_none_or(|last| last != text) {
            say(events, text);
        }
    }
}
