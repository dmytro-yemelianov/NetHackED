//! C's draws against the engine's.

use super::gen::Drawn;
use super::trace::Seg;

pub(super) struct Draws {
    pub agreed: usize,
    pub c_draws: usize,
    pub parted: Option<String>,
}

/// FNV-1a 64 of the lines `<call>=<result>\n` (oracle's `level drawhash`).
fn fnv(drawn: &[Drawn]) -> u64 {
    let bytes = drawn.iter().flat_map(|d| d.call.bytes().chain([b'\n']));
    bytes.fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    })
}

/// What parts at `seg`, the engine's draws from `at` on: the first draw that differs and
/// the words for it. A hashed run is told apart draw by draw by its short hashes; if they
/// all agree and the run's hash does not, the run's first draw stands for it.
fn parting(seg: &Seg, got: &[Drawn], at: usize, last: &str) -> Option<(usize, String)> {
    let rest = got.get(at..).unwrap_or_default();
    let rust = |i: usize| {
        rest.get(i).map_or("no more draws".to_string(), |d| {
            format!("{} at {}", d.call, d.at)
        })
    };
    match seg {
        Seg::Draw(c) => {
            let args: Vec<String> = c.args.iter().map(i64::to_string).collect();
            let call = format!("{}({})={}", c.func, args.join(","), c.result);
            let same = rest.first().is_some_and(|d| d.call == call);
            let text = || format!("draw {at}: C drew {call} at {}; Rust {}", c.site, rust(0));
            (!same).then(|| (at, text()))
        }
        Seg::Hash { n, hash, each } => {
            if rest.len() >= *n && fnv(&rest[..*n]) == *hash {
                return None;
            }
            let agrees =
                |(d, c): &(&Drawn, &u16)| (fnv(std::slice::from_ref(*d)) % 4093) as u16 == **c;
            let i = rest.iter().zip(each).take_while(agrees).count();
            let i = if i < *n { i } else { 0 };
            let (to, first) = (at + i, rust(i));
            let text = format!("draw {to}: C's hashed run after {last} has another; Rust {first}");
            Some((to, text))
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
    };
    let mut last = "the start".to_string();
    for seg in segs {
        if let Some((at, text)) = parting(seg, got, out.agreed, &last) {
            (out.agreed, out.parted) = (at, Some(text));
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
