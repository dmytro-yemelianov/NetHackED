//! The object that the map shows at a square (C `pager.c` `object_from_map`
//! and `look_at_object`).
//!
//! The map may show a type that no object there has: of a potion the hero has
//! not seen, only its class; to a hero who hallucinates, any type. C then
//! makes an object up for the look, with the draws of `mksobj`, and frees it.
//! `#name` and the far look of `;` and `/` (the agent's look.rs) ask here.
//! What it says of a monster, the mark `I` and a warning is in `monster`.
// not modelled: the list of nearby objects (`look_all`, no card).
// `that_is_a_mimic` names the object a mimic plays with `mimic_object`
// (makemon/appears.rs)

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId, ObjIdx};
use nethacked_dungeon::Posed;
use nethacked_i18n::objnam::{self, ObjKind, ObjView, TypeView};
use nethacked_i18n::StuckIn;
use nethacked_types::{Coord, ItemClass, Locale, Tile};
use rand::Rng;

use crate::mkobj::species::Mndx;
use crate::throw::closed_door;
use crate::uhitm::Shown;
use crate::world::SimulationWorld;

pub(crate) mod monster;
mod terrain;

/// What the map shows at a square that an object lies on.
#[derive(Debug, Clone, Copy)]
pub(crate) enum ObjGlyph {
    /// The look of this object.
    Of(ItemId),
    /// "Some potion" (C `glyph_is_generic_object`).
    Generic(ItemClass),
    /// A type that need not lie there, and the monster of a corpse or a statue: what a
    /// hallucinating hero sees, or what a mimic posed as.
    Type(ObjIdx, Option<Mndx>),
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
    /// The object the map shows at `at`; on the hero's square only while she
    /// does not see herself.
    // C: glyph_at (display.h), where glyph_is_object
    pub(crate) fn object_glyph_at(&self, at: Coord) -> Option<ObjGlyph> {
        let monster = self.actor_at(at);
        let (_, monsters) = self.compute_perception();
        let is_shown = |id: ActorId| match id == self.player_id {
            true => self.canspotself(),
            false => monsters.contains(&id),
        };
        if monster.is_some_and(is_shown) {
            return None; // the map shows the monster
        }
        self.remembered_object(at)
    }

    /// The object the hero remembers at `at`, also under a monster.
    // C: levl[x][y].glyph, where glyph_is_object
    pub(crate) fn remembered_object(&self, at: Coord) -> Option<ObjGlyph> {
        let shown = self.remembered_glyph(at)?;
        if let Some(posed) = self.remembered_pose(at) {
            return self.posed_object(posed);
        }
        // not modelled: an object the map still shows and that is gone: the
        // memory has its symbol, not its type (M8); buried objects (M8)
        let is_shown = |id: &ItemId| self.map_glyph_of(*id).0 == shown;
        let id = self.arena.items_at_floor(at).into_iter().find(is_shown)?;
        if self.hallucination() {
            // a statue in sight looks like a monster, and is remembered as an
            // object
            let cansee = || self.compute_perception().0.contains(&at);
            let statue = self.otyp(id) == Some(K::STATUE) && cansee();
            return (!statue).then(|| self.random_obj_to_glyph());
        }
        Some(match self.map_glyph_of(id).1 {
            true => ObjGlyph::Generic(self.arena.items[id].class),
            false => ObjGlyph::Of(id),
        })
    }

    /// The type of the object a mimic posed as; `None` for furniture and the strange object.
    // C: display.h glyph_to_obj, glyph_to_body_corpsenm
    fn posed_object(&self, posed: Posed) -> Option<ObjGlyph> {
        let Posed::Object { otyp, corpsenm } = posed else {
            return None;
        };
        if self.hallucination() {
            return Some(self.random_obj_to_glyph());
        }
        let otyp = ObjIdx::from_c_otyp(u16::try_from(otyp).ok()?)?;
        let body = corpsenm.and_then(|m| self.species_index(MonsterSpeciesId(m as u16)));
        Some(ObjGlyph::Type(otyp, body))
    }

    /// The symbol the map has for the object it shows at `at`. A hero who
    /// hallucinates sees that of a random type, the one that
    /// [`Self::look_at_object`] names until the next draw.
    // C: part of `do_screen_description` (pager.c)
    pub fn object_symbol_at(&self, at: Coord) -> Option<char> {
        let class = match self.object_glyph_at(at)? {
            ObjGlyph::Of(id) => self.arena.items[id].class,
            ObjGlyph::Generic(class) => class,
            ObjGlyph::Type(otyp, _) => self.objects.row(otyp).class,
        };
        Some(self.class_symbol(class))
    }

    /// What an object looks like to a hero who hallucinates.
    // C: display.h random_obj_to_glyph
    fn random_obj_to_glyph(&self) -> ObjGlyph {
        // not modelled: the map keeps what it showed her. The engine's memory
        // has the true glyphs (M8), so each look at a square takes a new type,
        // also of an object out of sight or seen before she hallucinated
        let mut display = self.rng.clone(); // C newsym_rn2, as in `namefloorobj`
        let otyp = ObjIdx(display.random_range(0..ObjIdx::COUNT as u16));
        let corpse = otyp == K::CORPSE.obj_index();
        let species = self.ruleset.monsters.len();
        ObjGlyph::Type(otyp, corpse.then(|| display.random_range(0..species)))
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
            ObjGlyph::Type(otyp, body) => {
                let pile = self.arena.items_at_floor(at);
                let there = pile.into_iter().find(|id| self.obj_idx(*id) == Some(otyp));
                match there {
                    Some(id) => self.real_object(id),
                    None => made_up(self.view_of_type(otyp, body, false)),
                }
            }
        }
    }

    /// One object of the type, made for its name alone; `near`, seen up
    /// close (next to a hero who sees).
    // C: part of `object_from_map` (pager.c)
    fn view_of_type(&mut self, otyp: ObjIdx, body: Option<Mndx>, near: bool) -> ObjView {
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
        if near {
            self.observe_object(id);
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
    /// "a potion", "an ebony wand", "a dagger embedded in a wall". `None` if it
    /// shows none. A look at what is not itself on the map draws.
    pub fn look_at_object(&mut self, at: Coord) -> Option<String> {
        // a mimic there comes before an object of the type it plays
        if let Some(said) = self.look_at_mimic_object(at) {
            return Some(said);
        }
        if let Some(glyph) = self.object_glyph_at(at) {
            return Some(self.describe_object(glyph, at));
        }
        // a strange object that has left, no type an ObjGlyph can have
        match self.glyph_at(at) {
            Shown::Posed(Posed::Object { .. }) => Some(self.strange_object()),
            _ => None,
        }
    }

    /// `STRANGE_OBJECT`, which C makes for its name as any other type.
    // C: part of `look_at_object` (pager.c)
    pub(crate) fn strange_object(&mut self) -> String {
        self.next_ident(); // all that `mksobj` draws for it
        nethacked_i18n::t_explain("strange object", self.locale)
    }

    /// The object a mimic poses as at `at`: a made-up one of its type, seen
    /// up close next to a hero who sees, or "strange object" for
    /// `STRANGE_OBJECT`. To a hallucinating hero, a random object.
    // C: pager.c look_at_object, object_from_map (`mimic_obj`); display.h
    // obj_to_glyph
    fn look_at_mimic_object(&mut self, at: Coord) -> Option<String> {
        let mon = self.m_at(at)?;
        let (MApType::Object, otyp) = self.disguise_shown(mon)? else {
            return None;
        };
        // a statue's glyph comes first (statue_to_glyph): the mimic's statue
        let statue = otyp == u32::from(K::STATUE.obj_index().c_otyp());
        if self.hallucination() && !statue {
            return Some(self.describe_object(self.random_obj_to_glyph(), at));
        }
        let Some(otyp) = u16::try_from(otyp).ok().and_then(ObjIdx::from_c_otyp) else {
            return Some(self.strange_object());
        };
        // C: "if located at adjacent spot, mark it as having been seen up close"
        let near = at.is_adjacent(self.hero_coord()) && self.observes();
        // a mimic as a corpse or a statue (has_mcorpsenm); a slime mold's
        // fruit is C's only one (M8)
        let body = self.arena.actors[mon].mon.mcorpsenm;
        let body = body.filter(|_| otyp.kind() != Some(K::SLIME_MOLD));
        let body = body.and_then(|m| self.species_index(MonsterSpeciesId(m as u16)));
        let known = near || self.arena.actors[mon].mon.m_ap_dknown;
        let obj = made_up(self.view_of_type(otyp, body, known));
        self.arena.actors[mon].mon.m_ap_dknown |= obj.view.dknown; // M_AP_F_DKNOWN
        Some(self.name_on_map(obj, at))
    }

    /// [`Self::look_at_object`] of a glyph already taken from the map.
    // C: part of `look_at_object` (pager.c)
    pub(crate) fn describe_object(&mut self, glyph: ObjGlyph, at: Coord) -> String {
        let obj = self.object_from_map(glyph, at);
        self.name_on_map(obj, at)
    }

    /// The name of `obj`, which the map shows at `at`.
    // C: part of `look_at_object` (pager.c)
    fn name_on_map(&mut self, obj: MapObject, at: Coord) -> String {
        let func: fn(&ObjView, Locale) -> String = match obj.view.dknown {
            true => objnam::doname,
            false => objnam::doname_vague_quan,
        };
        let name = match obj.real {
            Some(id) if obj.view.dknown => {
                // doname_with_price
                let name = self.distant_name(id, func);
                name + &self.asked_price(id)
            }
            Some(id) => self.distant_name(id, func),
            None => func(&obj.view, self.locale),
        };
        let stuck = self.stuck_in(at).map(|what| what.after_name(self.locale));
        name + stuck.unwrap_or_default()
    }

    /// What an object at `at` is stuck in.
    // C: part of `look_at_object` (pager.c)
    fn stuck_in(&self, at: Coord) -> Option<StuckIn> {
        // not modelled: " (buried)" (M8); a tree, which no tile is (M8)
        match self.level.get_tile(at) {
            Tile::Stone | Tile::SecretCorr => Some(StuckIn::Stone),
            Tile::Wall { .. } | Tile::DrawbridgeWall | Tile::SecretDoor { .. } => {
                Some(StuckIn::Wall)
            }
            door if closed_door(door) => Some(StuckIn::Door),
            pool if pool.is_pool() => Some(StuckIn::Water),
            lava if lava.is_lava() => Some(StuckIn::Lava),
            _ => None,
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
