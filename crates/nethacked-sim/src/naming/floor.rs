//! Calling the type of an object on the map (do_name.c `namefloorobj`).

use nethacked_arena::ItemId;
use nethacked_data::role_tables::{rank_of, role_stats};
use nethacked_i18n::{objnam, Messages};
use nethacked_types::Coord;
use rand::Rng;

use crate::events::GameEvent;
use crate::pager::{MapObject, ObjGlyph};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The question about the object at `at`, or under the hero; `None` when
    /// C does not ask: [`Self::namefloorobj`] then says why.
    pub fn namefloorobj_prompt(&mut self, at: Option<Coord>) -> Option<String> {
        let shown = at.and_then(|at| self.object_glyph_at(at));
        if self.hallucination() || matches!(shown, Some(ObjGlyph::Generic(_))) {
            return None; // the line has draws: it is the action's
        }
        let id = self.floor_type_to_call(at).ok()?;
        let idx = self.obj_idx(id)?;
        Some(self.call_question(idx, &self.obj_view_unobserved(id)))
    }

    /// The hero calls the type of the object at `at`, or under her, by `name`,
    /// as [`Self::docall`]. Or C's line.
    // C: do_name.c namefloorobj
    pub fn namefloorobj(&mut self, at: Option<Coord>, name: &str, events: &mut Vec<GameEvent>) {
        match self.floor_type_to_call(at) {
            Ok(id) => {
                if let Some(idx) = self.obj_idx(id) {
                    self.docall_type(idx, name);
                }
            }
            Err(line) => say(events, &line),
        }
    }

    /// The object to call, or what C says instead.
    fn floor_type_to_call(&mut self, at: Option<Coord>) -> Result<ItemId, String> {
        let locale = self.locale;
        let here = self.hero_coord();
        let at = at.unwrap_or(here);
        let obj = match at == here {
            true => self.object_under_hero(),
            false => self.object_glyph_at(at).map(|glyph| {
                // getpos describes what its cursor lands on, and so observes
                // an object a knight's jump away; not modelled: what else the
                // cursor passes on its way there (U-67)
                self.describe_object(glyph, at);
                self.object_from_map(glyph, at)
            }),
        };
        let Some(MapObject { real, view }) = obj else {
            return Err(Messages::no_object_there(at == here, locale).into());
        };
        let (what, plural) = (objnam::simpleonames(&view, locale), view.quan > 1);
        if self.hallucination() {
            let name = self.name_for_the_hero();
            return Err(Messages::decides_to_call_you(&what, plural, name, locale));
        }
        // C's call_ok takes the generic types, which have a look
        let callable = |id| {
            let idx = self.obj_idx(id);
            idx.is_some_and(|idx| self.objtyp_is_callable(idx))
        };
        if !real.is_none_or(callable) {
            let line = Messages::cant_be_assigned_a_type_name(&what, plural, locale);
            return Err(line);
        }
        match real {
            Some(id) if view.dknown => Ok(id),
            _ => Err(Messages::dont_know_well_enough(&what, plural, locale)),
        }
    }

    /// The top object under the hero (C `vobj_at`).
    fn object_under_hero(&self) -> Option<MapObject> {
        let pile = self.arena.items_at_floor(self.hero_coord());
        pile.first().map(|id| self.real_object(*id))
    }

    /// The `unames[]` of `namefloorobj`: what an object calls a hero who
    /// hallucinates. Only `roguename` draws from the game's stream.
    fn name_for_the_hero(&mut self) -> &'static str {
        // C rn2_on_display_rng: the engine has no second stream, so a copy of
        // the first gives the numbers and the game's draws stay C's
        let mut display = self.rng.clone();
        let role = role_stats(self.role_name());
        // not modelled: a female role name ("Priestess"), roles not in the
        // engine (M7)
        let role_name = role.map_or("Player", |r| r.name);
        let female = self.hero_female();
        let level = display.random_range(0..30) + 1;
        let rank = role.map_or("Player", |r| rank_of(r, level, female));
        // not modelled: bogusmon, two of C's six names (M8)
        let unames = [role_name, rank, self.roguename(), "Wibbly Wobbly"];
        unames[display.random_range(0..unames.len())]
    }

    /// One of the authors of rogue.
    // C: do_name.c roguename
    pub(crate) fn roguename(&mut self) -> &'static str {
        // not modelled: the environment's ROGUEOPTS
        if self.rn2(3) == 0 {
            "Glenn Wichman"
        } else if self.rn2(2) != 0 {
            "Michael Toy"
        } else {
            "Kenneth Arnold"
        }
    }
}
