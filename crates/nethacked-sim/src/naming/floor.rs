//! Calling the type of an object on the map (do_name.c `namefloorobj`).

use nethacked_arena::ItemId;
use nethacked_data::role_tables::{rank_of, role_stats};
use nethacked_i18n::Messages;
use nethacked_types::Coord;
use rand::Rng;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The question about the object at `at`, or under the hero; `None` when
    /// C does not ask: [`Self::namefloorobj`] then says why.
    pub fn namefloorobj_prompt(&mut self, at: Option<Coord>) -> Option<String> {
        if self.hallucination() {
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
        let Some(id) = self.object_on_map(at) else {
            return Err(Messages::no_object_there(at == here, locale).into());
        };
        let what = self.simpleonames(id);
        let plural = self.arena.items[id].quantity > 1;
        let callable = self.obj_idx(id);
        let callable = callable.is_some_and(|idx| self.objtyp_is_callable(idx));
        if self.hallucination() {
            let name = self.name_for_the_hero();
            let line = Messages::decides_to_call_you(&what, plural, name, locale);
            Err(line)
        } else if !callable {
            let line = Messages::cant_be_assigned_a_type_name(&what, plural, locale);
            Err(line)
        } else if !self.dknown(id) {
            Err(Messages::dont_know_well_enough(&what, plural, locale))
        } else {
            Ok(id)
        }
    }

    /// The top object under the hero (C `vobj_at`), or the one the map shows
    /// at `at`. One next to the hero is seen up close.
    // C: part of `object_from_map` (pager.c)
    fn object_on_map(&mut self, at: Coord) -> Option<ItemId> {
        let pile = self.arena.items_at_floor(at);
        let here = self.hero_coord();
        if at == here {
            return pile.last().copied();
        }
        let shown = self.remembered_glyph(at)?;
        let monster = self.actor_at(at);
        if monster.is_some_and(|id| self.compute_perception().1.contains(&id)) {
            return None; // the map shows the monster
        }
        // not modelled: an object the map still shows and that is gone: the
        // memory has its symbol, not its type (M6); buried objects (M7); a
        // mimic (M5)
        let is_shown = |id: &ItemId| self.object_glyph(&self.arena.items[*id]) == shown;
        let id = pile.into_iter().rev().find(is_shown)?;
        // getpos describes what its cursor lands on (pager.c look_at_object),
        // and `distant_name` observes an object a knight's jump away
        self.distant_name(id, nethacked_i18n::objnam::doname);
        if at.is_adjacent(here) && self.observes() {
            self.observe_object(id);
        }
        Some(id)
    }

    /// The `unames[]` of `namefloorobj`: what an object calls a hero who
    /// hallucinates. Only `roguename` draws from the game's stream.
    fn name_for_the_hero(&mut self) -> &'static str {
        // C rn2_on_display_rng: the engine has no second stream, so a copy of
        // the first gives the numbers and the game's draws stay C's
        let mut display = self.rng.clone();
        let role = role_stats(&self.role_name);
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
    fn roguename(&mut self) -> &'static str {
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
