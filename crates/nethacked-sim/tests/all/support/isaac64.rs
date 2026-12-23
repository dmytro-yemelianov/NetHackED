//! C's dice over ISAAC64 (rnd.c), a safe-Rust port kept as a test oracle.
//!
//! Copied from the rust-anything spike (`docs/plans/2026-12-09-rust-anything-spike.md`),
//! `~/.cache/nethacked-spikes/ra/wrap/rust/wrap-rs/src/port.rs`, without its `w_*`
//! wrapper entry points. It matched C on the 1,439 recorded cases in
//! `tests/oracle/dice/cases.jsonl`. Never used by product code.
#![allow(dead_code)]

use std::ffi::c_int;

pub use nethacked_sim::oracle::isaac64::Isaac64;

// C: rnd.c RND
fn rnd_raw(g: &mut Isaac64, x: c_int) -> c_int {
    (g.next_u64() % (x as i64 as u64)) as c_int
}

fn sgn_i(n: c_int) -> c_int {
    if n < 0 {
        -1
    } else {
        (n != 0) as c_int
    }
}

/// C: rnd.c rn2
pub fn rn2_with(g: &mut Isaac64, x: c_int) -> c_int {
    rnd_raw(g, x)
}
/// C: rnd.c rnd
pub fn rnd_with(g: &mut Isaac64, x: c_int) -> c_int {
    rnd_raw(g, x) + 1
}
/// C: rnd.c rnl (luck = Luck)
pub fn rnl_with(g: &mut Isaac64, luck: c_int, x: c_int) -> c_int {
    let mut adj = luck;
    if x <= 15 {
        adj = (adj.abs() + 1) / 3 * sgn_i(adj);
    }
    let mut i = rnd_raw(g, x);
    if adj != 0 && rn2_with(g, 37 + adj.abs()) != 0 {
        i -= adj;
        if i < 0 {
            i = 0;
        } else if i >= x {
            i = x - 1;
        }
    }
    i
}
/// C: rnd.c d
pub fn d_with(g: &mut Isaac64, n: c_int, x: c_int) -> c_int {
    let mut tmp = n;
    for _ in 0..n {
        tmp = tmp.wrapping_add(rnd_raw(g, x));
    }
    tmp
}
/// C: rnd.c rne (level = u.ulevel)
pub fn rne_with(g: &mut Isaac64, level: c_int, x: c_int) -> c_int {
    let utmp = if level < 15 { 5 } else { level / 3 };
    let mut tmp = 1;
    while tmp < utmp && rn2_with(g, x) == 0 {
        tmp += 1;
    }
    tmp
}
/// C: rnd.c rnz
pub fn rnz_with(g: &mut Isaac64, level: c_int, i: c_int) -> c_int {
    let mut x = i as i64;
    let mut tmp = 1000i64;
    tmp += rn2_with(g, 1000) as i64;
    tmp *= rne_with(g, level, 4) as i64;
    if rn2_with(g, 2) != 0 {
        x *= tmp;
        x /= 1000;
    } else {
        x *= 1000;
        x /= tmp;
    }
    x as c_int
}

/// The generator seeded like the C wrapper: `(unsigned long) seed`, sign-extended.
pub fn seeded(seed: c_int) -> Isaac64 {
    Isaac64::new(seed as i64 as u64)
}
