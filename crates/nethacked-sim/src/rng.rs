//! C-named random draws on the world's single RNG stream (C: rnd.c).
//!
//! Every helper makes the same sampling call the call sites used before, so a
//! migrated site draws the same value from the same stream position. With an
//! oracle tape attached (feature `oracle`), each helper returns the next
//! recorded C draw instead.

use rand::Rng;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// `rn2(x)`: `0..x`. `x == 0` returns 0 without a draw (C rn2 debug path).
    // C: rnd.c rn2
    #[cfg_attr(feature = "oracle", track_caller)]
    pub fn rn2(&mut self, x: u32) -> u32 {
        if let Some(r) = self.taped("rn2", &[x.into()]) {
            return r as u32;
        }
        if x == 0 {
            return 0;
        }
        if let Some(v) = self.raw_next() {
            return (v % u64::from(x)) as u32;
        }
        self.rng.random_range(0..x)
    }

    /// `rnd(x)`: `1..=x`. `x == 0` returns 0 without a draw.
    // C: rnd.c rnd
    #[cfg_attr(feature = "oracle", track_caller)]
    pub fn rnd(&mut self, x: u32) -> u32 {
        if let Some(r) = self.taped("rnd", &[x.into()]) {
            return r as u32;
        }
        if x == 0 {
            return 0;
        }
        if let Some(v) = self.raw_next() {
            return (v % u64::from(x)) as u32 + 1;
        }
        self.rng.random_range(1..=x)
    }

    /// `rn1(x, y)`: `y + rn2(x)`.
    // C: rnd.c rn1
    #[cfg_attr(feature = "oracle", track_caller)]
    pub fn rn1(&mut self, x: u32, y: i32) -> i32 {
        y + self.rn2(x) as i32
    }

    /// `rnl(x)`: `rn2(x)` pulled toward 0 by good Luck.
    // C: rnd.c rnl
    #[cfg_attr(feature = "oracle", track_caller)]
    pub fn rnl(&mut self, x: u32) -> u32 {
        if let Some(r) = self.taped("rnl", &[x.into()]) {
            return r as u32;
        }
        if x == 0 {
            return 0;
        }
        let luck = self.luck();
        let mut adjustment = luck;
        if x <= 15 {
            adjustment = (luck.abs() + 1) / 3 * luck.signum();
        }
        let mut i = self.rn2(x) as i64;
        if adjustment != 0 && self.rn2(37 + adjustment.unsigned_abs()) != 0 {
            i -= i64::from(adjustment);
            i = i.clamp(0, i64::from(x) - 1);
        }
        i as u32
    }

    /// C `shuffle_int_array(indices, count)`: the troubles in another order.
    // C: rnd.c shuffle_int_array
    pub(crate) fn shuffle_int_array<T>(&mut self, indices: &mut [T]) {
        for i in (1..indices.len()).rev() {
            let iswap = self.rn2(i as u32 + 1) as usize;
            indices.swap(i, iswap);
        }
    }

    /// `d(n, x)`: `n` dice of `x` sides, drawn in order.
    // C: rnd.c d
    #[cfg_attr(feature = "oracle", track_caller)]
    pub fn d(&mut self, n: u32, x: u32) -> u32 {
        if let Some(r) = self.taped("d", &[n.into(), x.into()]) {
            return r as u32;
        }
        (0..n).map(|_| self.rnd(x)).sum()
    }

    /// `rne(x)`: geometric draw capped by hero level.
    // C: rnd.c rne
    #[cfg_attr(feature = "oracle", track_caller)]
    pub fn rne(&mut self, x: u32) -> u32 {
        if let Some(r) = self.taped("rne", &[x.into()]) {
            return r as u32;
        }
        let level = self.arena.actors.get(self.player_id).map_or(1, |p| p.level);
        let cap = if level < 15 { 5 } else { level / 3 };
        let mut tmp = 1;
        while tmp < cap && self.rn2(x) == 0 {
            tmp += 1;
        }
        tmp
    }

    /// With an oracle tape attached, the next C draw, checked against
    /// `func(args)`; C logs outer calls only, so a taped wrapper makes no
    /// inner draws.
    #[cfg(feature = "oracle")]
    #[track_caller]
    fn taped(&mut self, func: &str, args: &[i64]) -> Option<i64> {
        self.replay.tape.take(func, args)
    }

    /// The next raw draw, if any are attached.
    #[cfg(feature = "oracle")]
    fn raw_next(&mut self) -> Option<u64> {
        self.replay.raw.next()
    }

    /// C `wizard`: the debug mode, that the games of the traces are played in.
    // not modelled: the debug mode of play (M8)
    #[cfg(feature = "oracle")]
    pub(crate) fn wizard(&self) -> bool {
        self.replay.wizard
    }

    #[cfg(not(feature = "oracle"))]
    #[inline(always)]
    pub(crate) fn wizard(&self) -> bool {
        false
    }

    #[cfg(not(feature = "oracle"))]
    #[inline(always)]
    fn raw_next(&mut self) -> Option<u64> {
        None
    }

    #[cfg(not(feature = "oracle"))]
    #[inline(always)]
    fn taped(&mut self, _func: &str, _args: &[i64]) -> Option<i64> {
        None
    }

    /// `rnz(i)`: log-spread scaling of `i`.
    // C: rnd.c rnz
    #[cfg_attr(feature = "oracle", track_caller)]
    pub fn rnz(&mut self, i: i32) -> i32 {
        if let Some(r) = self.taped("rnz", &[i.into()]) {
            return r as i32;
        }
        let mut x = i64::from(i);
        let mut tmp = 1000i64;
        tmp += i64::from(self.rn2(1000));
        tmp *= i64::from(self.rne(4));
        if self.rn2(2) != 0 {
            x = x * tmp / 1000;
        } else {
            x = x * 1000 / tmp;
        }
        x as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    #[test]
    fn small_draws() {
        let mut w = SimulationWorld::new_with_seed(7);
        assert_eq!(w.rn2(0), 0);
        assert_eq!(w.rnd(1), 1);
        assert_eq!(w.d(3, 1), 3);
    }

    #[test]
    fn rn2_matches_the_raw_stream() {
        let mut w = SimulationWorld::new_with_seed(42);
        w.rng = ChaCha8Rng::seed_from_u64(42);
        let got = w.rn2(17);
        assert_eq!(got, ChaCha8Rng::seed_from_u64(42).random_range(0..17u32));
    }

    #[test]
    fn rnl_with_zero_luck_is_rn2() {
        let mut w = SimulationWorld::new_with_seed(3);
        let mut v = w.clone();
        assert_eq!(w.rnl(10), v.rn2(10));
    }
}
