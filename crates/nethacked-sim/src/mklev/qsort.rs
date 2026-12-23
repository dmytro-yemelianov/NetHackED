//! The C library's `qsort`, which is not stable: which of two equal elements comes first is
//! the library's affair, and `sort_rooms` shows it (mklev.c:216). This is the order of the
//! macOS library that C's traces were recorded with, found from its comparisons and checked
//! against it on random arrays of 8 to 40 elements, and against every recorded level.
//! There are at most MAXNROFROOMS (40) rooms, so what it does for more is not here, nor its
//! way out when it splits too often.

use std::cmp::Ordering::{self, Equal, Greater, Less};

/// Up to this many elements are sorted by insertion.
const FEW: usize = 7;

/// Sorts `v` by `cmp`, equal elements in the order the library leaves them.
pub(super) fn qsort<T>(mut v: &mut [T], cmp: &impl Fn(&T, &T) -> Ordering) {
    loop {
        if v.len() <= FEW {
            insertion(v, cmp, usize::MAX);
            return;
        }
        let (less, greater, swapped) = partition(v, cmp);
        // nothing was out of place: it may be sorted already
        if !swapped && insertion(v, cmp, 1 + v.len() / 4) {
            return;
        }
        qsort(&mut v[..less], cmp);
        let from = v.len() - greater;
        v = &mut v[from..];
    }
}

/// Whether `v` is sorted by insertion in no more than `most` swaps. If not, it stays as it
/// is by then.
fn insertion<T>(v: &mut [T], cmp: &impl Fn(&T, &T) -> Ordering, most: usize) -> bool {
    let mut swaps = 0;
    for m in 1..v.len() {
        let mut l = m;
        while l > 0 && cmp(&v[l - 1], &v[l]) == Greater {
            v.swap(l, l - 1);
            l -= 1;
            swaps += 1;
            if swaps > most {
                return false;
            }
        }
    }
    true
}

/// The place of the middle one of three.
fn med3<T>(v: &[T], cmp: &impl Fn(&T, &T) -> Ordering, [a, b, c]: [usize; 3]) -> usize {
    let is = |x: usize, y: usize, o: Ordering| cmp(&v[x], &v[y]) == o;
    if is(a, b, Less) {
        match (is(b, c, Less), is(a, c, Less)) {
            (true, _) => b,
            (false, true) => c,
            (false, false) => a,
        }
    } else {
        match (is(b, c, Greater), is(a, c, Less)) {
            (true, _) => b,
            (false, true) => a,
            (false, false) => c,
        }
    }
}

/// Parts `v` into what is less than its middle, equal to it and greater: how many are less,
/// how many greater, and whether any was swapped.
fn partition<T>(v: &mut [T], cmp: &impl Fn(&T, &T) -> Ordering) -> (usize, usize, bool) {
    let n = v.len();
    v.swap(0, med3(v, cmp, [0, n / 2, n - 1]));
    // the equal ones wait at both ends: before `a`, and from `d` on
    let (mut a, mut b, mut c, mut d) = (1, 1, n, n);
    let mut swapped = false;
    loop {
        while b < c {
            match cmp(&v[b], &v[0]) {
                Greater => break,
                Equal => {
                    swapped = true;
                    v.swap(a, b);
                    a += 1;
                }
                Less => {}
            }
            b += 1;
        }
        while b < c {
            match cmp(&v[c - 1], &v[0]) {
                Less => break,
                Equal => {
                    swapped = true;
                    d -= 1;
                    v.swap(c - 1, d);
                }
                Greater => {}
            }
            c -= 1;
        }
        if b >= c {
            break;
        }
        v.swap(b, c - 1);
        swapped = true;
        b += 1;
        c -= 1;
    }
    let (less, greater) = (b - a, d - c);
    for i in 0..a.min(less) {
        v.swap(i, b - a.min(less) + i);
    }
    let ends = greater.min(n - d);
    for i in 0..ends {
        v.swap(b + i, n - ends + i);
    }
    (less, greater, swapped)
}
