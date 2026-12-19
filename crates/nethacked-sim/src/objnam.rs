//! The facts C's naming functions read of an object, collected into one view
//! for `nethacked-i18n` to render (the `names` and `grammar` lanes).

mod corpse;
mod doname;
mod forms;
mod view;
mod xname;

pub(crate) use view::the_unique_pm;
