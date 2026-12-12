//! The names of objects (C `objnam.c`), rendered from the sim's plain view
//! (the `names` and `grammar` lanes).

mod corpse;
mod doname;
mod doname_uk;
mod forms;
mod view;
mod worn;
mod xname;
mod xname_uk;

pub use doname::{doname, doname2, doname_vague_quan, erosion_matters};
pub use view::{Damageable, MonView, ObjKind, ObjView, TypeView};
pub use worn::WornPhrase;
pub(crate) use xname::mshot_xname;
pub use xname::{fruitname, obj_is_pname, obj_typename, simple_typename, the_unique_obj, xname};
