//! C `xname_flags` (N1): naming an object the hero looks at, and the names
//! of object types.

use nethacked_arena::ItemId;
use nethacked_data::{ObjIdx, RoleId};
use nethacked_i18n::objnam;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `xname(obj)` with what it does to the object: a unique object whose
    /// type is not known loses `known`, and the hero observes the object
    /// unless blind. `xname` gives the same text and stores nothing.
    // C: objnam.c xname_flags
    pub fn xname_observe(&mut self, id: ItemId) -> String {
        self.observe_for_name(id);
        objnam::xname(&self.obj_view(id), self.locale)
    }

    /// What `xname_flags` changes before it names `id` (objnam.c:619-630).
    // C: objnam.c xname_flags
    pub(crate) fn observe_for_name(&mut self, id: ItemId) {
        let typ = self.obj_view_unobserved(id).typ;
        if !typ.name_known && typ.uses_known && typ.unique {
            if let Some(item) = self.arena.items.get_mut(id) {
                item.obj.known = false;
            }
        }
        if !self.blind() {
            self.observe_object(id);
        }
        self.priest_sees_blessing(id);
        let artifact = |o: &nethacked_arena::ItemRecord| o.artifact_id.is_some() && o.obj.dknown;
        if self.arena.items.get(id).is_some_and(artifact) {
            self.find_artifact(id);
        }
    }

    /// A Priest who names an object, even far away, knows its blessing.
    // C: part of `xname_flags` (objnam.c)
    pub(crate) fn priest_sees_blessing(&mut self, id: ItemId) {
        if !self.role_is(nethacked_data::RoleId::Priest) {
            return;
        }
        if let Some(item) = self.arena.items.get_mut(id) {
            item.obj.bknown = true;
        }
    }

    /// C `obj_typename(otyp)`: "ring of protection called prot (ruby)".
    // C: objnam.c obj_typename
    pub fn obj_typename(&self, idx: ObjIdx) -> String {
        objnam::obj_typename(
            &self.type_view(idx),
            self.role_is(RoleId::Samurai),
            self.locale,
        )
    }

    /// C `simple_typename(otyp)`: the name or the look, and no more.
    // C: objnam.c simple_typename
    pub fn simple_typename(&self, idx: ObjIdx) -> String {
        objnam::simple_typename(
            &self.type_view(idx),
            self.role_is(RoleId::Samurai),
            self.locale,
        )
    }

    /// C `safe_typename(otyp)`: the type's true name, for a message about
    /// data that may be wrong.
    // C: objnam.c safe_typename
    pub fn safe_typename(&self, idx: ObjIdx) -> String {
        let mut typ = match idx.index() < self.objects.len() {
            true => self.type_view(idx),
            false => return glorkum(idx),
        };
        if typ.actual.is_none() {
            return glorkum(idx);
        }
        typ.name_known = true;
        objnam::simple_typename(&typ, self.role_is(RoleId::Samurai), self.locale)
    }
}

/// `safe_typename`'s name for an object that does not exist.
fn glorkum(idx: ObjIdx) -> String {
    // not modelled: impossible("safe_typename: %s"), a wizard-mode report
    format!("glorkum[{}]", idx.index())
}
