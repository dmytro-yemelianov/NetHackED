//! The object that the map shows at a square (C `pager.c` `object_from_map`
//! and `look_at_object`).
//!
//! The map may show a type that no object there has: of a potion the hero has
//! not seen, only its class. C then makes an object up for the look, with the
//! draws of `mksobj`, and frees it.
//! Only `#name` asks here.
// not modelled: the callers that do not ask here yet: farlook (pager.c lookat,
// the agent's look.rs) and the list of nearby objects (pager.c look_all), both
// call cluster U-71; a mimic (pager.c mhidden_description, uhitm.c
// that_is_a_mimic; M5)

use nethacked_arena::ItemId;
use nethacked_i18n::objnam::{self, ObjKind, ObjView, TypeView};
use nethacked_types::{Coord, ItemClass, Locale};

use crate::world::SimulationWorld;

/// What the map shows at a square that an object lies on.
#[derive(Debug, Clone, Copy)]
pub(crate) enum ObjGlyph {
    /// The look of this object.
    Of(ItemId),
    /// "Some potion" (C `glyph_is_generic_object`).
    Generic(ItemClass),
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
        if monster.is_some_and(|id| self.compute_perception().1.contains(&id)) {
            return None; // the map shows the monster
        }
        // not modelled: an object the map still shows and that is gone: the
        // memory has its symbol, not its type (M6); buried objects (M7); a
        // mimic (M5)
        let is_shown = |id: &ItemId| self.map_glyph_of(*id).0 == shown;
        let id = self.arena.items_at_floor(at).into_iter().find(is_shown)?;
        Some(match self.map_glyph_of(id).1 {
            true => ObjGlyph::Generic(self.arena.items[id].class),
            false => ObjGlyph::Of(id),
        })
    }

    /// The object at `at` that the map shows as `glyph`, or one like it: no
    /// object has a generic type, so C makes one, with a number of its own. A
    /// real one next to the hero is seen up close.
    // C: pager.c object_from_map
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
                MapObject {
                    real: None,
                    view: generic_object(class),
                }
            }
        }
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

    // C: pager.c look_at_object
    pub(crate) fn describe_object(&mut self, glyph: ObjGlyph, at: Coord) -> String {
        let obj = self.object_from_map(glyph, at);
        // not modelled: doname_with_price, what a shop asks (M5)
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
