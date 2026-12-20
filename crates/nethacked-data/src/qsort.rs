//! The C library's `qsort` as the oracle's orders what compares equal. C
//! leaves the order of equal keys to its library (`init_mongen_order`,
//! makemon.c:1824); the oracle, built on macOS, links the system's:
//! Bentley and McIlroy's partition, an insertion sort below 8 elements, and
//! after a partition that swapped nothing an insertion sort given up after
//! `1 + n / 4` swaps. Checked against the system `qsort` on the species
//! table and on random arrays (F95).

use std::cmp::Ordering;

/// Sorts `v` as the oracle's C library `qsort` does.
// C: makemon.c init_mongen_order (the libc qsort it calls)
pub fn qsort<T>(v: &mut [T], cmp: &mut impl FnMut(&T, &T) -> Ordering) {
    let mut v = v;
    loop {
        let n = v.len();
        if n < 8 {
            insertion(v, cmp, usize::MAX);
            return;
        }
        let (pa, pb, pc, pd, swapped) = partition(v, cmp);
        let r = pa.min(pb - pa);
        vecswap(v, 0, pb - r, r);
        let r = (pd - pc).min(n - pd - 1);
        vecswap(v, pb, n - r, r);
        if !swapped && insertion(v, cmp, 1 + n / 4) {
            return;
        }
        let (d1, d2) = (pb - pa, pd - pc);
        let (head, tail) = v.split_at_mut(n - d2);
        if d1 > 1 {
            qsort(&mut head[..d1], cmp);
        }
        if d2 <= 1 {
            return;
        }
        v = tail;
    }
}

/// The pivot, a median of three (of nine past 40), moved to the front; the
/// keys equal to it gathered at both ends. Gives `pa`, `pb`, `pc`, `pd` and
/// whether anything was swapped.
fn partition<T>(
    v: &mut [T],
    cmp: &mut impl FnMut(&T, &T) -> Ordering,
) -> (usize, usize, usize, usize, bool) {
    let n = v.len();
    let (mut pl, mut pm, mut pn) = (0, n / 2, n - 1);
    if n > 40 {
        let d = n / 8;
        pl = med3(v, (pl, pl + d, pl + 2 * d), cmp);
        pm = med3(v, (pm - d, pm, pm + d), cmp);
        pn = med3(v, (pn - 2 * d, pn - d, pn), cmp);
    }
    let pivot = med3(v, (pl, pm, pn), cmp);
    v.swap(0, pivot);
    let (mut pa, mut pb, mut pc, mut pd, mut swapped) = (1, 1, n - 1, n - 1, false);
    loop {
        while pb <= pc {
            let o = cmp(&v[pb], &v[0]);
            if o.is_gt() {
                break;
            } else if o.is_eq() {
                v.swap(pa, pb);
                (pa, swapped) = (pa + 1, true);
            }
            pb += 1;
        }
        while pb <= pc {
            let o = cmp(&v[pc], &v[0]);
            if o.is_lt() {
                break;
            } else if o.is_eq() {
                v.swap(pc, pd);
                (pd, swapped) = (pd - 1, true);
            }
            pc -= 1;
        }
        if pb > pc {
            return (pa, pb, pc, pd, swapped);
        }
        v.swap(pb, pc);
        (pb, pc, swapped) = (pb + 1, pc - 1, true);
    }
}

fn med3<T>(
    v: &[T],
    (a, b, c): (usize, usize, usize),
    cmp: &mut impl FnMut(&T, &T) -> Ordering,
) -> usize {
    if cmp(&v[a], &v[b]).is_lt() {
        if cmp(&v[b], &v[c]).is_lt() {
            b
        } else if cmp(&v[a], &v[c]).is_lt() {
            c
        } else {
            a
        }
    } else if cmp(&v[b], &v[c]).is_gt() {
        b
    } else if cmp(&v[a], &v[c]).is_lt() {
        a
    } else {
        c
    }
}

/// An insertion sort; false when it gave up after more than `bound` swaps.
fn insertion<T>(v: &mut [T], cmp: &mut impl FnMut(&T, &T) -> Ordering, bound: usize) -> bool {
    let mut swaps = 0;
    for pm in 1..v.len() {
        let mut pl = pm;
        while pl > 0 && cmp(&v[pl - 1], &v[pl]).is_gt() {
            v.swap(pl, pl - 1);
            pl -= 1;
            swaps += 1;
            if swaps > bound {
                return false;
            }
        }
    }
    true
}

fn vecswap<T>(v: &mut [T], a: usize, b: usize, n: usize) {
    for i in 0..n {
        v.swap(a + i, b + i);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Equal keys of seven or fewer keep their order; past that, the order
    /// the macOS `qsort` gave these keys (the oracle's library).
    #[test]
    fn equal_keys_go_where_the_oracles_qsort_puts_them() {
        let sorted = |keys: &[u32]| {
            let mut order: Vec<usize> = (0..keys.len()).collect();
            qsort(&mut order, &mut |a, b| keys[*a].cmp(&keys[*b]));
            order
        };
        assert_eq!(sorted(&[1, 0, 0, 0, 1, 2, 0]), [1, 2, 3, 6, 0, 4, 5]);
        let keys = [32, 27, 1, 3, 1, 8, 3, 30, 4, 33, 55];
        assert_eq!(sorted(&keys), [2, 4, 6, 3, 8, 5, 1, 7, 0, 9, 10]);
        let many: Vec<u32> = (0..200).map(|i| (i * 7919 % 13) as u32).collect();
        let order = sorted(&many);
        assert!(order.windows(2).all(|w| many[w[0]] <= many[w[1]]));
    }
}
