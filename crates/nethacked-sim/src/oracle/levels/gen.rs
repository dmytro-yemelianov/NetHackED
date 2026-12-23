//! The engine's draws from raw numbers, each written down as C's `rng` line writes it: one
//! entry for each outer call. The arithmetic is [`crate::rng`]'s (rnd.c).

use std::collections::VecDeque;
use std::panic::Location;

use super::super::TapeMiss;

/// One draw the engine made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Drawn {
    /// `rn2(5)=3`, as a `drawhash` hashes it.
    pub call: String,
    /// The Rust place that drew.
    pub at: String,
}

/// The raw numbers left, the hero's Luck and level (`rnl`, `rne`) and what was drawn.
#[derive(Debug, Clone, Default)]
pub(crate) struct RawGen {
    pub raws: VecDeque<u64>,
    pub luck: i32,
    pub level: u32,
    pub log: Vec<Drawn>,
    /// The raw numbers used so far.
    pub used: usize,
}

impl RawGen {
    /// `raw % x`; a replay that uses the raw numbers up unwinds.
    fn below(&mut self, x: i64) -> i64 {
        let Some(v) = self.raws.pop_front() else {
            let rust = "more draws than the raw numbers given".to_string();
            std::panic::resume_unwind(Box::new(TapeMiss { rust, c: None }));
        };
        self.used += 1;
        (v % x as u64) as i64
    }

    // as rng.rs does it (rnd.c rne)
    fn rne(&mut self, x: i64) -> i64 {
        let cap = if self.level < 15 { 5 } else { self.level / 3 };
        let mut n = 1;
        while n < i64::from(cap) && self.below(x) == 0 {
            n += 1;
        }
        n
    }

    // as rng.rs does it (rnd.c rnl)
    fn rnl(&mut self, x: i64) -> i64 {
        let luck = i64::from(self.luck);
        let mut adjust = luck;
        if x <= 15 {
            adjust = (luck.abs() + 1) / 3 * luck.signum();
        }
        let mut i = self.below(x);
        if adjust != 0 && self.below(37 + adjust.abs()) != 0 {
            i = (i - adjust).clamp(0, x - 1);
        }
        i
    }

    // as rng.rs does it (rnd.c rnz)
    fn rnz(&mut self, i: i64) -> i64 {
        let mut x = i;
        let mut n = 1000 + self.below(1000);
        n *= self.rne(4);
        if self.below(2) != 0 {
            x = x * n / 1000;
        } else {
            x = x * 1000 / n;
        }
        x
    }

    /// The value of `func(args)` and whether C logs it (a draw of 0 sides is none).
    pub(crate) fn take(&mut self, func: &str, args: &[i64], at: &Location<'_>) -> (i64, bool) {
        let x = args[args.len() - 1];
        if x <= 0 && func != "rnz" {
            return (0, false);
        }
        let value = match func {
            "rn2" => self.below(x),
            "rnd" => self.below(x) + 1,
            "d" => (0..args[0]).map(|_| self.below(x) + 1).sum(),
            "rne" => self.rne(x),
            "rnl" => self.rnl(x),
            "rnz" => self.rnz(x),
            other => panic!("unknown draw {other}"),
        };
        let args: Vec<String> = args.iter().map(i64::to_string).collect();
        self.log.push(Drawn {
            call: format!("{func}({})={value}", args.join(",")),
            at: at.to_string(),
        });
        (value, true)
    }
}
