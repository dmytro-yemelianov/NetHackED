//! The one place where a test world of a hero alone is made: `PetType::None`,
//! so that no draw of `makedog` (C allmain.c:814) stands between the seed and
//! the test. A change to the new game's draws then moves none of them.
//! Worlds that replay a C trace do not come from here: they keep the pet C has.

use nethacked_data::{CharacterConfig, PetType};
use nethacked_sim::world::{SimulationWorld, Stream};

/// The default hero of `seed`, without a pet.
pub fn new(seed: u64) -> SimulationWorld {
    with(seed, CharacterConfig::default())
}

/// The hero of `config` on `seed`, without a pet (whatever `config.pettype` says).
pub fn with(seed: u64, config: CharacterConfig) -> SimulationWorld {
    let config = CharacterConfig {
        pettype: PetType::None,
        ..config
    };
    SimulationWorld::new_with_character(seed, config)
}

/// Every draw from here on comes from `seed`: what a new game drew before a world was staged
/// no longer moves the test.
#[allow(dead_code)] // not every test that has this hero stages her world
pub fn dice(w: &mut SimulationWorld, seed: u64) {
    w.rng = Stream::from(seed).rng;
}
