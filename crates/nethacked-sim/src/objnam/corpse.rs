//! The corpse names and the other uses of `xname` (N3), with what C's
//! functions do to the object they name. As in `xname.rs`, `_observe` marks a
//! name that observes it; the `&self` names never do.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_i18n::objnam::{self, Cxn, NameFn, ObjKind, ObjView};
use nethacked_types::{Coord, Locale};

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `corpse_xname(otmp, adjective, cxn_flags)`: "a cursed newt corpse".
    // C: objnam.c corpse_xname
    pub fn corpse_xname(&self, id: ItemId, adjective: &str, cxn: Cxn) -> String {
        objnam::corpse_xname(&self.obj_view_unobserved(id), adjective, cxn, self.locale)
    }

    /// C `cxname(obj)`: `xname`, but a corpse has its monster.
    // C: objnam.c cxname
    pub fn cxname_observe(&mut self, id: ItemId) -> String {
        objnam::cxname(&self.cxname_view(id), self.locale)
    }

    /// C `cxname_singular(obj)`: `cxname` of one of the stack.
    // C: objnam.c cxname_singular
    pub fn cxname_singular_observe(&mut self, id: ItemId) -> String {
        objnam::cxname_singular(&self.cxname_view(id), self.locale)
    }

    /// The object as `cxname` names it: `xname` observes it, `corpse_xname`
    /// does not.
    pub(crate) fn cxname_view(&mut self, id: ItemId) -> ObjView {
        let view = self.obj_view_unobserved(id);
        if view.typ.kind == ObjKind::Corpse {
            return view;
        }
        self.observed_view(id)
    }

    /// The object as `xname` names it, observed.
    pub(crate) fn observed_view(&mut self, id: ItemId) -> ObjView {
        self.observe_for_name(id);
        self.obj_view(id)
    }

    /// C `killer_xname(obj)` with what its `xname` leaves behind: the type
    /// has been encountered. The object is put back as it was. The text is
    /// English, as every name of `Killer`.
    // C: objnam.c killer_xname
    pub fn killer_xname_observe(&mut self, id: ItemId) -> String {
        let view = self.obj_view_unobserved(id);
        let named = !matches!(view.typ.kind, ObjKind::Corpse | ObjKind::SlimeMold);
        if named && !view.artifact && !self.blind() {
            self.observe_object(id);
            if let Some(item) = self.arena.items.get_mut(id) {
                item.obj.dknown = view.dknown;
            }
        }
        objnam::killer_xname(&view)
    }

    /// C `minimal_xname(obj)`: "potion", "brown potion" or "potion of object
    /// detection".
    // C: objnam.c minimal_xname
    pub fn minimal_xname(&self, id: ItemId) -> String {
        objnam::minimal_xname(&self.obj_view_unobserved(id), self.locale)
    }

    /// C `distant_name(obj, func)`: the object seen on the map. `func` is
    /// `objnam::xname` or `objnam::doname`. One close by, or an artifact in
    /// sight, is observed; any other shows only what is known already.
    // C: objnam.c distant_name
    pub fn distant_name(
        &mut self,
        id: ItemId,
        func: impl Fn(&ObjView, Locale) -> String,
    ) -> String {
        // not modelled: o_id, 0 once the game is over; only the shirt and
        // apron texts of xname_flags read it then (M7)
        let view = if self.seen_up_close(id) {
            self.observed_view(id)
        } else {
            // C ++gd.distantname
            self.obj_view_unobserved(id)
        };
        func(&view, self.locale)
    }

    /// `distant_name`'s test (objnam.c:387): `cansee` of the object's place,
    /// and within `neardist` of the hero unless it is an artifact.
    fn seen_up_close(&self, id: ItemId) -> bool {
        // not modelled: u.xray_range, 3 with the Eyes of the Overworld (M7)
        const R: usize = 2;
        const NEARDIST: usize = R * R * 2 - R;
        let Some(at) = self.get_obj_location(id) else {
            return false;
        };
        let here = self.hero_coord();
        let (dx, dy) = (at.x.abs_diff(here.x), at.y.abs_diff(here.y));
        let artifact = self.arena.items[id].artifact_id.is_some();
        (artifact || dx * dx + dy * dy <= NEARDIST) && self.compute_perception().0.contains(&at)
    }

    /// C `get_obj_location(obj, &x, &y, 0)`: on the floor or carried, not in
    /// a container.
    // C: zap.c get_obj_location
    fn get_obj_location(&self, id: ItemId) -> Option<Coord> {
        match self.arena.items.get(id)?.location {
            ItemLocation::Floor(at) => Some(at),
            ItemLocation::CarriedBy(who) => Some(self.arena.actors.get(who)?.coord),
            ItemLocation::InContainer(_) | ItemLocation::Limbo => None,
        }
    }

    /// C `short_oname(obj, func, altfunc, lenlimit)`: the name by `func` cut
    /// to `lenlimit`. `func` is one that observes (`xname`, `doname` or a
    /// form built on them), as at every call of C.
    // C: objnam.c short_oname
    pub fn short_oname_observe(
        &mut self,
        id: ItemId,
        func: NameFn<'_>,
        altfunc: Option<NameFn<'_>>,
        lenlimit: usize,
    ) -> String {
        let view = self.observed_view(id);
        objnam::short_oname(&view, func, altfunc, lenlimit, self.locale)
    }
}
