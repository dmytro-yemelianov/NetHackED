//! Regions: gas clouds (region.c), card R1. `shape` is what a region covers
//! and whom it holds, `run` its life and who comes and goes, `clouds` the gas,
//! `seen` what the hero sees of it.

mod clouds;
mod run;
mod seen;
mod shape;
#[cfg(test)]
mod tests;

pub(crate) use shape::squares;
