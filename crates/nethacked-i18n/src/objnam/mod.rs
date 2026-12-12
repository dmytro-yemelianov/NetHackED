//! The names of objects (C `objnam.c`), rendered from the sim's plain view
//! (the `names` and `grammar` lanes).

mod corpse;
mod doname;
mod forms;
mod view;
mod xname;
mod xname_uk;

pub use view::{Damageable, MonView, ObjKind, ObjView, TypeView};
pub use xname::{fruitname, obj_is_pname, obj_typename, simple_typename, the_unique_obj, xname};
