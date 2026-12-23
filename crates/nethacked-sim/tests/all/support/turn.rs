//! The hero's own draws in a turn (C allmain.c moveloop_core), for tests
//! that model an action's RNG stream. [`quiet`] turns off what varies (C's
//! debug flags for monsters and hunger; clairvoyance never due), so a turn
//! of a hero at full HP and Pw adds C's rn2(70) after the monsters' movement
//! ([`mongen`]) and, at its end, the exercise check of every tenth turn and
//! the engraving wipe's rn2(40 + 3 Dex) with its rnd(3) ([`wipe`]).
#![allow(dead_code)]

use nethacked_sim::{Attr, SimulationWorld};
use rand::Rng;
use rand_chacha::ChaCha8Rng;

/// No random monsters, no hunger, no random clairvoyance, nothing of the level
/// to be heard.
pub fn quiet(w: &mut SimulationWorld) {
    w.moveloop.debug_mongen = true;
    w.moveloop.debug_hunger = true;
    w.moveloop.seer_turn = u64::MAX;
    let f = &mut w.level.flags;
    (f.nfountains, f.nsinks) = (0, 0);
    (f.has_vault, f.has_shop, f.has_temple, f.has_court) = (false, false, false, false);
    (f.has_zoo, f.has_morgue, f.has_barracks) = (false, false, false);
    (f.has_beehive, f.has_swamp) = (false, false);
}

/// C `maybe_generate_rnd_mon`'s rn2(70).
pub fn mongen(rng: &mut ChaCha8Rng) {
    let _ = rng.random_range(0..70u32);
}

/// The end of turn `moves` (after it was counted): `exerper`'s Con
/// exercise every tenth turn, then the wipe.
pub fn wipe(rng: &mut ChaCha8Rng, w: &SimulationWorld, moves: u64) {
    if moves % 10 == 0 {
        let _ = rng.random_range(0..19u32);
    }
    let dex = w.acurr(Attr::Dex).max(0) as u32;
    if rng.random_range(0..40 + 3 * dex) == 0 {
        let _ = rng.random_range(1..=3u32);
    }
}

/// A whole quiet turn `moves` of a hero at full HP: [`mongen`], [`wipe`].
pub fn hero_turn(rng: &mut ChaCha8Rng, w: &SimulationWorld, moves: u64) {
    mongen(rng);
    wipe(rng, w, moves);
}

/// `n` quiet turns from `moves` (the first one counted is `moves + 1`).
pub fn hero_turns(rng: &mut ChaCha8Rng, w: &SimulationWorld, moves: u64, n: u64) {
    for m in moves + 1..=moves + n {
        hero_turn(rng, w, m);
    }
}
