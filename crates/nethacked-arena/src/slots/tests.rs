use super::*;
use nethacked_types::ItemId;
use slotmap::SlotMap;

struct Xorshift(u64);
impl Xorshift {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// Runs one random operation sequence against both stores.
fn compare_with_slotmap(seed: u64, steps: usize, save_every: Option<usize>) {
    let mut rng = Xorshift(seed | 1);
    let mut real: SlotMap<ItemId, u64> = SlotMap::with_key();
    let mut mine: Slots<ItemId, u64> = Slots::new();
    let mut live: Vec<ItemId> = Vec::new();
    let mut stale: Vec<ItemId> = Vec::new();
    for step in 0..steps {
        // Saving only the new store must change nothing observable.
        if save_every.is_some_and(|n| step % n == n - 1) {
            let json = serde_json::to_string(&mine).unwrap();
            mine = serde_json::from_str(&json).unwrap();
        }
        match rng.next() % 10 {
            0..=4 => {
                let value = rng.next();
                let (a, b) = (real.insert(value), mine.insert(value));
                assert_eq!(a, b, "insert key differs at step {step}, seed {seed}");
                live.push(a);
            }
            5..=7 if !live.is_empty() => {
                let key = live.swap_remove(rng.next() as usize % live.len());
                assert_eq!(real.remove(key), mine.remove(key));
                stale.push(key);
            }
            8 if !stale.is_empty() => {
                let key = stale[rng.next() as usize % stale.len()];
                assert_eq!(real.get(key), mine.get(key));
                assert_eq!(real.remove(key), mine.remove(key));
            }
            _ if rng.next() % 7 == 0 => {
                let modulus = 2 + rng.next() % 3;
                real.retain(|_, v| *v % modulus != 0);
                mine.retain(|_, v| *v % modulus != 0);
                live.retain(|k| real.contains_key(*k));
            }
            _ if rng.next() % 40 == 0 => {
                real.clear();
                mine.clear();
                live.clear();
            }
            _ => {}
        }
        assert_eq!(real.len(), mine.len());
        assert!(
            real.iter().eq(mine.iter()),
            "iteration differs at step {step}"
        );
        for key in live.iter().chain(&stale) {
            assert_eq!(real.get(*key), mine.get(*key));
        }
    }
}

#[test]
fn slots_give_the_keys_slotmap_gives() {
    for seed in 1..200 {
        compare_with_slotmap(seed, 300, None);
    }
}

#[test]
fn a_save_does_not_change_the_keys() {
    for seed in 1..200 {
        compare_with_slotmap(seed, 300, Some(3));
    }
}

#[test]
fn slotmap_itself_reorders_its_free_slots_on_a_save() {
    // The defect this store exists to remove, pinned so a slotmap upgrade is noticed.
    let mut a: SlotMap<ItemId, u8> = SlotMap::with_key();
    let keys: Vec<_> = (0..4).map(|n| a.insert(n)).collect();
    a.remove(keys[2]);
    a.remove(keys[0]);
    let mut b: SlotMap<ItemId, u8> =
        serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
    assert_ne!(a.insert(9), b.insert(9));
}

#[test]
fn a_corrupt_free_list_is_refused() {
    let occupied = r#"{"slots":[{"version":1,"value":5}],"free":[1]}"#;
    assert!(serde_json::from_str::<Slots<ItemId, u8>>(occupied).is_err());
    let missing = r#"{"slots":[{"version":2,"value":null}],"free":[]}"#;
    assert!(serde_json::from_str::<Slots<ItemId, u8>>(missing).is_err());
    let range = r#"{"slots":[],"free":[3]}"#;
    assert!(serde_json::from_str::<Slots<ItemId, u8>>(range).is_err());
}
