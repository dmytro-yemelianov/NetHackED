//! What a zap marks as it goes: C's `context.bypasses`, `go.obj_zapped` and
//! `gp.poly_zapped`; an object's own mark is its `obj.bypass`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZapState {
    /// C `svc.context.bypasses` (context.h:168): some object has its
    /// `bypass` mark.
    pub bypasses: bool,
    /// C `go.obj_zapped` (decl.h:753): the zap hit an object.
    pub obj_zapped: bool,
    /// C `gp.poly_zapped` (decl.h:802): the material of which the polymorphed
    /// pile may make a golem, -1 for none.
    pub poly_zapped: i32,
}
