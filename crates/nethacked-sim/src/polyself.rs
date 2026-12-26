//! The hero's change of form (C polyself.c): a form's powers in `uasmon`,
//! which she takes in `transform`, the change into it in `polymon`, what it does
//! to her armor in `armor`, the way back to her own in `rehumanize`, the answers and
//! the lycanthrope in `asks`, a new self
//! in `newman`, a golem's in `golem`.

mod armor;
mod asks;
pub(crate) mod class;
mod golem;
mod newman;
mod polymon;
mod rehumanize;
mod transform;
mod uasmon;

pub(crate) use golem::{AD_COLD, AD_ELEC, AD_FIRE};
pub(crate) use transform::{
    POLY_CONTROLLED, POLY_LOW_CTRL, POLY_MONSTER, POLY_NOFLAGS, POLY_REVERT,
};
