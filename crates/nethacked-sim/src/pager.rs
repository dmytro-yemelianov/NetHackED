//! The object that the map shows at a square (C `pager.c` `object_from_map`
//! and `look_at_object`).
//!
//! The map may show a type that no object there has: of a potion the hero has
//! not seen, only its class; to a hero who hallucinates, any type. C then
//! makes an object up for the look, with the draws of `mksobj`, and frees it.
//! Only `#name` asks here.
// not modelled: the callers that do not ask here yet: farlook (`lookat`, the
// agent's look.rs); the list of nearby objects (`look_all`, call cluster U-71);
// a mimic (`mhidden_description`, `that_is_a_mimic`; M5)

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, ObjIdx};
use nethacked_i18n::objnam::{self, ObjKind, ObjView, TypeView};
use nethacked_types::{Coord, ItemClass, Locale};
use rand::Rng;

use crate::mkobj::species::Mndx;
use crate::world::SimulationWorld;

/// What the map shows at a square that an object lies on.
#[derive(Debug, Clone, Copy)]
pub(crate) enum ObjGlyph {
    /// The look of this object.
    Of(ItemId),
    /// "Some potion" (C `glyph_is_generic_object`).
    Generic(ItemClass),
    /// The type a hallucinating hero sees, and the monster of a corpse.
    Random(ObjIdx, Option<Mndx>),
}

/// The object that a glyph stands for.
pub(crate) struct MapObject {
    /// The object that lies there; `None` for one made up for the look
    /// (C `fakeobj`).
    pub(crate) real: Option<ItemId>,
    /// What the hero knows of it.
    pub(crate) view: ObjView,
}

impl SimulationWorld {
    /// The object the map shows at `at`, which is not the hero's square.
    // C: glyph_at (display.h), where glyph_is_object
    pub(crate) fn object_glyph_at(&self, at: Coord) -> Option<ObjGlyph> {
        let shown = self.remembered_glyph(at)?;
        let monster = self.actor_at(at);
        let (cansee, monsters) = self.compute_perception();
        if monster.is_some_and(|id| monsters.contains(&id)) {
            return None; // the map shows the monster
        }
        // not modelled: an object the map still shows and that is gone: the
        // memory has its symbol, not its type (M6); buried objects (M7); a
        // mimic (M5)
        let is_shown = |id: &ItemId| self.map_glyph_of(*id).0 == shown;
        let id = self.arena.items_at_floor(at).into_iter().find(is_shown)?;
        if self.hallucination() {
            // a statue in sight looks like a monster, and is remembered as an
            // object
            let statue = self.otyp(id) == Some(K::STATUE) && cansee.contains(&at);
            return (!statue).then(|| self.random_obj_to_glyph());
        }
        Some(match self.map_glyph_of(id).1 {
            true => ObjGlyph::Generic(self.arena.items[id].class),
            false => ObjGlyph::Of(id),
        })
    }

    /// What an object looks like to a hero who hallucinates.
    // C: display.h random_obj_to_glyph
    fn random_obj_to_glyph(&self) -> ObjGlyph {
        // not modelled: the map keeps what it showed her. The engine's memory
        // has the true glyphs (M7), so each look at a square takes a new type,
        // also of an object out of sight or seen before she hallucinated
        let mut display = self.rng.clone(); // C newsym_rn2, as in `namefloorobj`
        let otyp = ObjIdx(display.random_range(0..ObjIdx::COUNT as u16));
        let corpse = otyp == K::CORPSE.obj_index();
        let species = self.ruleset.monsters.len();
        ObjGlyph::Random(otyp, corpse.then(|| display.random_range(0..species)))
    }

    /// The object at `at` that the map shows as `glyph`, or one like it, which
    /// C makes: no object has a generic type, and one of a random type need
    /// not lie there. A real one next to the hero is seen up close.
    // C: part of `object_from_map` (pager.c)
    pub(crate) fn object_from_map(&mut self, glyph: ObjGlyph, at: Coord) -> MapObject {
        match glyph {
            ObjGlyph::Of(id) => {
                if at.is_adjacent(self.hero_coord()) && self.observes() {
                    self.observe_object(id);
                }
                self.real_object(id)
            }
            ObjGlyph::Generic(class) => {
                self.next_ident(); // all that `mksobj` draws for it
                made_up(generic_object(class))
            }
            ObjGlyph::Random(otyp, body) => {
                let pile = self.arena.items_at_floor(at);
                let there = pile.into_iter().find(|id| self.obj_idx(*id) == Some(otyp));
                match there {
                    Some(id) => self.real_object(id),
                    None => made_up(self.view_of_type(otyp, body)),
                }
            }
        }
    }

    /// One object of the type, made for its name alone.
    // C: part of `object_from_map` (pager.c)
    fn view_of_type(&mut self, otyp: ObjIdx, body: Option<Mndx>) -> ObjView {
        let id = match otyp.kind() {
            Some(kind) => self.mksobj(kind, false, false),
            // a look that the shuffle gave to no type: any object of its class
            None => self.mkobj(Some(self.objects.row(otyp).class), false),
        };
        if body.is_some() {
            self.put_corpsenm(id, body);
        }
        if self.oclass(id) == Some(ItemClass::Coin) {
            self.arena.items[id].quantity = 2; // to force pluralization
        }
        let view = self.obj_view_unobserved(id);
        self.dealloc_obj(id); // with the timers that C stops
        view
    }

    /// `id` as the hero knows it now.
    pub(crate) fn real_object(&self, id: ItemId) -> MapObject {
        MapObject {
            real: Some(id),
            view: self.obj_view_unobserved(id),
        }
    }

    /// What getpos and farlook say of the object that the map shows at `at`:
    /// "a potion", "an ebony wand". `None` if it shows none.
    pub fn look_at_object(&mut self, at: Coord) -> Option<String> {
        let glyph = self.object_glyph_at(at)?;
        Some(self.describe_object(glyph, at))
    }

    /// [`Self::look_at_object`] of a glyph already taken from the map.
    // C: part of `look_at_object` (pager.c)
    pub(crate) fn describe_object(&mut self, glyph: ObjGlyph, at: Coord) -> String {
        let obj = self.object_from_map(glyph, at);
        // not modelled: doname_with_price, what a shop asks (M5); where the
        // object is stuck, " embedded in a wall", " in water" and so on, which
        // farlook needs (no card)
        let func: fn(&ObjView, Locale) -> String = match obj.view.dknown {
            true => objnam::doname,
            false => objnam::doname_vague_quan,
        };
        match obj.real {
            Some(id) => self.distant_name(id, func),
            None => func(&obj.view, self.locale),
        }
    }
}

/// C `fakeobj`.
fn made_up(view: ObjView) -> MapObject {
    MapObject { real: None, view }
}

/// One object of the generic type of `class` (objects.h `GENERIC`), as
/// `mksobj` leaves it without `init`: nothing is known of it.
fn generic_object(class: ItemClass) -> ObjView {
    ObjView {
        typ: TypeView {
            class,
            kind: ObjKind::Plain,
            name_known: false,
            ..TypeView::default()
        },
        known: false,
        dknown: false,
        bknown: false,
        rknown: false,
        cknown: false,
        lknown: false,
        identified: false,
        ..ObjView::default()
    }
}
