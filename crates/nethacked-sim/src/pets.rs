//! Pets (C dog.c, dogmove.c, sounds.c). X1 wrote the seams; lane `pets` (P1,
//! P2) fills the files.
//!
//! - `make`: a pet's extension and the pet of a new game;
//! - `food`: what a pet makes of an object; `race`: who is kin;
//! - `tame`: taming, a pet made wary, a pet abused; `sounds`: their noises;
//! - `eat`: a pet's meal; `dogmove`: a pet's turn.

mod dogmove;
mod eat;
mod food;
mod make;
mod race;
mod sounds;
mod tame;
