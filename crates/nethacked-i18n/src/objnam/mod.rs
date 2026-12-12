//! The names of objects (C `objnam.c`), rendered from the sim's plain view
//! (the `names` and `grammar` lanes).

pub use corpse::{
    corpse_xname, cxname, cxname_singular, killer_xname, minimal_xname, mshot_xname, short_oname,
    Cxn, NameFn,
};
pub use forms::{
    actualoname, ansimpleoname, aobjnam, bare_artifactname, safe_qbuf, simpleonames, singular,
    thesimpleoname, tobjnam, yname, yname2, yobjnam, yobjnam2, ysimple_name, ysimple_name2, Whose,
};

mod corpse;
mod doname;
mod forms;
mod view;
mod xname;
mod xname_uk;

pub use view::{Damageable, MonView, ObjKind, ObjView, TypeView};
pub use xname::{fruitname, obj_is_pname, obj_typename, simple_typename, the_unique_obj, xname};
