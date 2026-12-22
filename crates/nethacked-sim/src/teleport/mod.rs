//! Teleports of the hero, of monsters and of objects, within a level and
//! between levels (C teleport.c, do.c `deferred_goto`), card E1.

mod command;
pub(crate) mod goto;
mod level;
mod monster;
mod object;
mod traps;

#[cfg(test)]
mod tests;
