//! C's draws against the engine's.

use super::gen::Drawn;
use super::trace::Seg;

pub(super) struct Draws {
    pub agreed: usize,
    pub c_draws: usize,
    pub parted: Option<String>,
    /// The draws of the run that parted, 0 for a `rng` line.
    pub span: usize,
}

/// FNV-1a 64 of the lines `<call>=<result>\n` (oracle's `level drawhash`).
fn fnv(drawn: &[Drawn]) -> u64 {
    let bytes = drawn.iter().flat_map(|d| d.call.bytes().chain([b'\n']));
    bytes.fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    })
}

/// The flip of a level file draws after every stub of the file, so its `rn2(2)` often
/// meets another draw of C's by chance. A draw of the engine's file is C's only at the
/// function named here.
const ONLY_AT: [(&str, &str); 1] = [("splev/frame/flip.rs:", "flip_level_rnd ")];

fn placed(rust: &Drawn, c_site: &str) -> bool {
    ONLY_AT
        .iter()
        .all(|(file, c)| !rust.at.contains(file) || c_site.starts_with(c))
}

/// What parts at `seg`, the engine's draws from `at` on.
fn parting(seg: &Seg, got: &[Drawn], at: usize, last: &str) -> Option<String> {
    let rest = got.get(at..).unwrap_or_default();
    let rust = rest.first().map_or("no more draws".to_string(), |d| {
        format!("{} at {}", d.call, d.at)
    });
    match seg {
        Seg::Draw(c) => {
            let args: Vec<String> = c.args.iter().map(i64::to_string).collect();
            let call = format!("{}({})={}", c.func, args.join(","), c.result);
            let site = &c.site;
            let same = rest
                .first()
                .is_some_and(|d| d.call == call && placed(d, site));
            (!same).then(|| format!("draw {at}: C drew {call} at {site}; Rust {rust}"))
        }
        Seg::Hash { n, hash } => {
            let same = rest.len() >= *n && fnv(&rest[..*n]) == *hash;
            let to = at + n;
            (!same).then(|| {
                format!(
                    "draws {at}..{to}: a hashed run of C's after {last} differs; \
                     Rust starts it with {rust}"
                )
            })
        }
    }
}

pub(super) fn compare_draws(segs: &[Seg], got: &[Drawn]) -> Draws {
    let count = |s: &Seg| match s {
        Seg::Draw(_) => 1,
        Seg::Hash { n, .. } => *n,
    };
    let mut out = Draws {
        agreed: 0,
        c_draws: segs.iter().map(count).sum(),
        parted: None,
        span: 0,
    };
    let mut last = "the start".to_string();
    for seg in segs {
        if let Some(text) = parting(seg, got, out.agreed, &last) {
            out.parted = Some(text);
            out.span = count(seg) - 1;
            return out;
        }
        if let Seg::Draw(c) = seg {
            last = c.site.clone();
        }
        out.agreed += count(seg);
    }
    if let Some(extra) = got.get(out.agreed) {
        let (at, call, place) = (out.agreed, &extra.call, &extra.at);
        out.parted = Some(format!(
            "draw {at}: C has none left; Rust {call} at {place}"
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::super::Draw;
    use super::*;

    #[test]
    fn the_flips_draw_is_not_taken_for_another_of_cs() {
        let c = |site: &str| {
            Seg::Draw(Draw {
                func: "rn2".into(),
                args: vec![2],
                result: 1,
                site: site.into(),
            })
        };
        let flip = [Drawn {
            call: "rn2(2)=1".into(),
            at: "crates/nethacked-sim/src/splev/frame/flip.rs:209:33".into(),
        }];
        let other = compare_draws(&[c("find_montype sp_lev.c:3156")], &flip);
        assert_eq!((other.agreed, other.parted.is_some()), (0, true));
        let own = compare_draws(&[c("flip_level_rnd sp_lev.c:975")], &flip);
        assert_eq!((own.agreed, own.parted), (1, None));
    }
}
