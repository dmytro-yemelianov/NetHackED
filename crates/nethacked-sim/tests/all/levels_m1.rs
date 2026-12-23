//! M1: C's `sort_rooms`, against its traces. `fixup_special` is proved by the whole replays
//! of levels_i1.rs.

use nethacked_sim::oracle::{self, LevelTrace};
use nethacked_sim::world::SimulationWorld;

/// The rooms of every recorded level that C sorted, put back in the order they were made in
/// (`roomnoidx`) and sorted again: those of one left edge too come out as C's.
// C: mklev.c sort_rooms
#[test]
fn rooms_are_sorted_as_c_sorts_them() {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/oracle/traces/levels"
    );
    let (mut sorted, mut unstable) = (0, 0);
    for file in std::fs::read_dir(dir).expect("the traces") {
        let file = file.unwrap().path();
        if file.extension().is_none_or(|e| e != "trace") {
            continue;
        }
        let name = file.file_stem().unwrap().to_str().unwrap();
        let t = LevelTrace::parse(&oracle::load(&format!("levels/{name}")));
        for made in &t.levels {
            let Some(mark) = made.mark("end") else {
                continue;
            };
            let mut w = t.c_world(mark).0;
            let order = |w: &SimulationWorld| -> Vec<_> {
                let rooms = w.level.rooms.iter();
                rooms.map(|r| (r.x1, r.roomnoidx)).collect()
            };
            let c = order(&w);
            if c.len() < 2 || !c.is_sorted_by_key(|r| r.0) {
                continue; // a level file's rooms, which C does not sort
            }
            let mut stable = c.clone();
            stable.sort_by_key(|r| r.1);
            w.level.rooms.sort_by_key(|r| r.roomnoidx);
            w.sort_rooms();
            assert_eq!(order(&w), c, "{name} {}", made.name);
            sorted += 1;
            stable.sort_by_key(|r| r.0);
            unstable += usize::from(stable != c);
        }
    }
    assert_eq!((sorted, unstable), (72, 5));
}
