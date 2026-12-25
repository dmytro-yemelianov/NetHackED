//! Gate 2 (card I2): a recording of a batch game that goes down the new dungeon replays to
//! the same world. `batch.rs` replays every bot on the first levels.

use nethacked_agent::batch::{self, GameSpec};
use nethacked_data::roles::RoleId;

#[test]
fn a_recording_that_goes_down_the_dungeon_replays_to_the_same_world() {
    let spec = GameSpec {
        bot: "tactical".into(),
        role: RoleId::Wizard,
        seed: 45,
        max_turns: 1000,
    };
    let (text, footer) = batch::record(&spec).unwrap();
    assert!(footer.panic.is_none() && footer.depth > 5, "{footer:?}");
    assert_eq!(batch::replay(&text).unwrap(), footer);
}
