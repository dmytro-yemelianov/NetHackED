//! ISAAC64 (isaac64.c), the generator of C's games, a safe-Rust port that matched C on the
//! recorded cases of `tests/oracle/dice/cases.jsonl`, and what the oracle kit seeds it with.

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
}

/// The oracle kit's seeds (rnglog.patch, `sys_random_seed`): a splitmix64 stream from the
/// trace's seed, one number per `init_random` and `reseed_random`.
pub fn splitmix(seed: u64) -> impl Iterator<Item = u64> {
    let mut state = seed;
    std::iter::repeat_with(move || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    })
}
