//! Pets (C dog.c, dogmove.c, sounds.c). X1 wrote the seams; lane `pets` (P1,
//! P2) fills the files.
//!
//! - `make`: a pet's extension and the pet of a new game;
//! - `food`: what a pet makes of an object; `race`: who is kin;
//! - `tame`: taming, a pet made wary, a pet abused; `sounds`: their noises;
//! - `eat`: a pet's meal; `hunger`: its hunger; `pack`: what it carries
//!   and fetches; `goal`: where it goes; `fight`: whom it fights;
//!   `target`: whom it shoots at (P3); `dogmove`: its turn.

mod dogmove;
mod eat;
mod familiar;
mod fight;
mod food;
mod goal;
mod hunger;
mod make;
mod pack;
mod race;
mod sounds;
mod tame;
mod target;

pub(crate) use goal::is_room;
pub(crate) use race::same_race;
pub(crate) use sounds::growl_sound;
