//! The overview and a level's name through `step`.

use crate::WasmGameSession;

#[test]
fn a_level_is_named_and_told_by_the_overview() {
    let mut s = WasmGameSession::new(1).unwrap();
    let asked = s.step("annotate", None, None, None);
    assert!(
        asked.contains("What do you want to call this dungeon level?"),
        "{asked}"
    );
    s.step("answer", Some("home".into()), None, None);
    let overview = s.step("overview", None, None, None);
    assert!(overview.contains("\\\"home\\\""), "{overview}");
}
