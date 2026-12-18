//! ISAAC64 and C's dice (rnd.c), a safe-Rust port kept as a test oracle.
//!
//! Copied from the rust-anything spike (`docs/plans/2026-12-09-rust-anything-spike.md`),
//! `~/.cache/nethacked-spikes/ra/wrap/rust/wrap-rs/src/port.rs`, without its `w_*`
//! wrapper entry points. It matched C on the 1,439 recorded cases in
//! `tests/oracle/dice/cases.jsonl`. Never used by product code.
#![allow(dead_code)]

use std::ffi::c_int;

const SZ: usize = 256; // ISAAC64_SZ, 1 << ISAAC64_SZ_LOG (8)

/// C: isaac64.c isaac64_ctx
pub struct Isaac64 {
    n: usize,
    r: [u64; SZ],
    m: [u64; SZ],
    a: u64,
    b: u64,
    c: u64,
}

// C: isaac64.c lower_bits / upper_bits
fn lower_bits(x: u64) -> usize {
    ((x & (((SZ as u64) - 1) << 3)) >> 3) as usize
}
fn upper_bits(y: u64) -> usize {
    ((y >> (8 + 3)) & ((SZ as u64) - 1)) as usize
}

// C: isaac64.c isaac64_mix
fn mix(x: &mut [u64; 8]) {
    const SHIFT: [u32; 8] = [9, 9, 23, 15, 14, 20, 17, 14];
    let mut i = 0;
    while i < 8 {
        x[i] = x[i].wrapping_sub(x[(i + 4) & 7]);
        x[(i + 5) & 7] ^= x[(i + 7) & 7] >> SHIFT[i];
        x[(i + 7) & 7] = x[(i + 7) & 7].wrapping_add(x[i]);
        i += 1;
        x[i] = x[i].wrapping_sub(x[(i + 4) & 7]);
        x[(i + 5) & 7] ^= x[(i + 7) & 7] << SHIFT[i];
        x[(i + 7) & 7] = x[(i + 7) & 7].wrapping_add(x[i]);
        i += 1;
    }
}

impl Isaac64 {
    /// C: rnd.c init_isaac64 + isaac64.c isaac64_init/isaac64_reseed (8-byte little-endian seed)
    pub fn new(seed: u64) -> Self {
        let mut s = Isaac64 {
            n: 0,
            r: [0; SZ],
            m: [0; SZ],
            a: 0,
            b: 0,
            c: 0,
        };
        s.r[0] ^= seed;
        let mut x = [0x9E37_79B9_7F4A_7C13u64; 8];
        for _ in 0..4 {
            mix(&mut x);
        }
        for src in [false, true] {
            for i in (0..SZ).step_by(8) {
                let from = if src { &s.m } else { &s.r };
                for (xj, v) in x.iter_mut().zip(&from[i..i + 8]) {
                    *xj = xj.wrapping_add(*v);
                }
                mix(&mut x);
                s.m[i..i + 8].copy_from_slice(&x);
            }
        }
        s.update();
        s
    }

    // C: isaac64.c isaac64_update (the four-way unrolled body folded into one step)
    fn update(&mut self) {
        let mut a = self.a;
        self.c = self.c.wrapping_add(1);
        let mut b = self.b.wrapping_add(self.c);
        for i in 0..SZ {
            let x = self.m[i];
            let other = self.m[(i + SZ / 2) % SZ];
            a = match i & 3 {
                0 => !(a ^ (a << 21)),
                1 => a ^ (a >> 5),
                2 => a ^ (a << 12),
                _ => a ^ (a >> 33),
            }
            .wrapping_add(other);
            let y = self.m[lower_bits(x)].wrapping_add(a).wrapping_add(b);
            self.m[i] = y;
            b = self.m[upper_bits(y)].wrapping_add(x);
            self.r[i] = b;
        }
        self.b = b;
        self.a = a;
        self.n = SZ;
    }

    /// C: isaac64.c isaac64_next_uint64
    pub fn next_u64(&mut self) -> u64 {
        if self.n == 0 {
            self.update();
        }
        self.n -= 1;
        self.r[self.n]
    }

    // C: rnd.c RND
    fn rnd_raw(&mut self, x: c_int) -> c_int {
        (self.next_u64() % (x as i64 as u64)) as c_int
    }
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
    g.rnd_raw(x)
}
/// C: rnd.c rnd
pub fn rnd_with(g: &mut Isaac64, x: c_int) -> c_int {
    g.rnd_raw(x) + 1
}
/// C: rnd.c rnl (luck = Luck)
pub fn rnl_with(g: &mut Isaac64, luck: c_int, x: c_int) -> c_int {
    let mut adj = luck;
    if x <= 15 {
        adj = (adj.abs() + 1) / 3 * sgn_i(adj);
    }
    let mut i = g.rnd_raw(x);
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
        tmp = tmp.wrapping_add(g.rnd_raw(x));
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
