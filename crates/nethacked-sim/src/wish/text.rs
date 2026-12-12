//! C's string calls on the wish's line (hacklib.c; `BSTRCMPI`, objnam.c:66), by
//! bytes as C has them: a name the player gave may hold any letters.

/// C `BUFSZ` (global.h:389): `getlin` hands a wish at most `BUFSZ - 1` bytes.
const BUFSZ: usize = 256;

/// C's `char buf[BUFSZ]` with the wish in it. A string ends at a NUL; a piece
/// that was cut off stays in the buffer, where C's pointers still reach it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Buf(Vec<u8>);

impl Buf {
    /// The line as `getlin` and `mungspaces` leave it.
    pub(super) fn new(line: &str) -> Self {
        let read = line.bytes().take(BUFSZ - 1).take_while(|&c| c != 0);
        Self(mungspaces(read))
    }

    /// The C string that starts at `p`.
    pub fn at(&self, p: usize) -> &[u8] {
        let tail = self.0.get(p..).unwrap_or_default();
        let end = tail.iter().position(|&c| c == 0);
        &tail[..end.unwrap_or(tail.len())]
    }

    /// C `eos(p)`.
    pub(super) fn eos(&self, p: usize) -> usize {
        p + self.at(p).len()
    }

    /// C `*p = '\0'`.
    pub(super) fn cut(&mut self, p: usize) {
        if let Some(c) = self.0.get_mut(p) {
            *c = 0;
        }
    }

    /// C `strcpy(p, s)`: what stood there is overwritten, past the old end too.
    pub(super) fn put(&mut self, p: usize, s: &[u8]) {
        let end = p + s.len();
        self.0.resize(self.0.len().max(end + 1), 0);
        self.0[p..end].copy_from_slice(s);
        self.0[end] = 0;
    }

    /// `s` in a buffer of its own (C `globbuf`), behind this one: its start.
    pub(super) fn apart(&mut self, s: &[u8]) -> usize {
        let p = self.0.len() + 1;
        self.put(p, s);
        p
    }
}

/// C `mungspaces(bp)`: runs of blanks to one, none at either end; a newline
/// ends the line.
// C: hacklib.c mungspaces
pub(crate) fn mungspaces(line: impl Iterator<Item = u8>) -> Vec<u8> {
    let mut out = Vec::new();
    for c in line.take_while(|&c| c != b'\n') {
        let c = if c == b'\t' { b' ' } else { c };
        if c != b' ' || out.last().is_some_and(|&last| last != b' ') {
            out.push(c);
        }
    }
    if out.last() == Some(&b' ') {
        out.pop();
    }
    out
}

/// C `!strncmpi(s, prefix, strlen(prefix))`.
pub(super) fn starts_ci(s: &[u8], prefix: &str) -> bool {
    let head = s.get(..prefix.len());
    head.is_some_and(|head| head.eq_ignore_ascii_case(prefix.as_bytes()))
}

/// C `!BSTRCMPI(s, eos(s) - strlen(suffix), suffix)`.
pub(super) fn ends_ci(s: &[u8], suffix: &str) -> bool {
    let tail = s.len().checked_sub(suffix.len()).map(|i| &s[i..]);
    tail.is_some_and(|tail| tail.eq_ignore_ascii_case(suffix.as_bytes()))
}

/// C `!strcmpi(s, t)`.
pub(super) fn eq_ci(s: &[u8], t: &str) -> bool {
    s.eq_ignore_ascii_case(t.as_bytes())
}

/// C `strstri(s, sub)`: where `sub` first stands, in any case.
// C: hacklib.c strstri
pub(super) fn strstri(s: &[u8], sub: &str) -> Option<usize> {
    let mut places = s.windows(sub.len());
    places.position(|place| place.eq_ignore_ascii_case(sub.as_bytes()))
}

/// C `strsubst(s, orig, new)`, but in any case: C looks for `orig` as it is
/// written, and its callers here loop forever on "Helmet" (see `wishymatch`).
// C: hacklib.c strsubst
pub(super) fn strsubst(s: &[u8], orig: &str, new: &str) -> Vec<u8> {
    match strstri(s, orig) {
        Some(p) => [&s[..p], new.as_bytes(), &s[p + orig.len()..]].concat(),
        None => s.to_vec(),
    }
}

/// How many digits `s` starts with.
pub(super) fn digits(s: &[u8]) -> usize {
    s.iter().take_while(|c| c.is_ascii_digit()).count()
}

/// How many spaces `s` starts with.
pub(super) fn spaces(s: &[u8]) -> usize {
    s.iter().take_while(|&&c| c == b' ').count()
}

/// C's `atoi(s)` as its library has it: `(int) strtol(s, 0, 10)`, which stops
/// at the limits of a `long` and drops the high half.
pub(super) fn atoi(s: &[u8]) -> i32 {
    let s = s.trim_ascii_start();
    let (sign, s) = match s.first() {
        Some(b'-') => (-1, &s[1..]),
        Some(b'+') => (1, &s[1..]),
        _ => (1, s),
    };
    let value = s[..digits(s)].iter().fold(0i64, |n, c| {
        n.saturating_mul(10)
            .saturating_add(sign * i64::from(c - b'0'))
    });
    value as i32
}

/// C `fuzzymatch(s1, s2, ignore_chars, TRUE)`: the same text, letter case and
/// `ignore_chars` aside.
// C: hacklib.c fuzzymatch
pub(super) fn fuzzymatch(s1: &[u8], s2: &[u8], ignore_chars: &[u8]) -> bool {
    fn kept<'a>(s: &'a [u8], ignore: &'a [u8]) -> impl Iterator<Item = u8> + 'a {
        let kept = s.iter().filter(|c| !ignore.contains(c));
        kept.map(u8::to_ascii_lowercase)
    }
    kept(s1, ignore_chars).eq(kept(s2, ignore_chars))
}
