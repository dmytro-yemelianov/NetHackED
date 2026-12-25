//! The names of objects (C `objnam.c`), rendered from the sim's plain view
//! (the `names` and `grammar` lanes).

pub use corpse::{
    corpse_xname, cxname, cxname_singular, killer_xname, minimal_xname, mshot_xname, short_oname,
    Cxn, NameFn,
};
pub use forms::{
    actualoname, ansimpleoname, aobjnam, bare_artifactname, is_plural, safe_qbuf, shk_your,
    simpleonames, singular, thesimpleoname, tobjnam, yname, yname2, yobjnam, yobjnam2,
    ysimple_name, ysimple_name2, Whose,
};

mod corpse;
mod doname;
mod doname_uk;
mod forms;
mod looks;
mod texts;
mod view;
mod worn;
mod xname;
mod xname_uk;

pub use doname::{
    doname, doname2, doname_number, doname_vague_quan, erosion_matters, is_empty, shown_buc,
};
pub use looks::{look_text_uk, look_uk};
pub use texts::{apron_text, tshirt_text};
pub use view::{Damageable, MonView, ObjKind, ObjView, Shine, TypeView};
pub use worn::{Bound, WornPhrase};
pub use xname::{fruitname, obj_is_pname, obj_typename, simple_typename, the_unique_obj, xname};
