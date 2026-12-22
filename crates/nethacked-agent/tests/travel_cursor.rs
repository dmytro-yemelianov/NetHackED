//! Where the cursor of `_` starts (C cmd.c dotravel).

use nethacked_agent::AgentSession;

#[test]
fn the_travel_cursor_starts_on_the_cached_goal_else_on_the_hero() {
    let mut s = AgentSession::new(7).unwrap();
    let hero = s.player_coord().unwrap();
    for empty in [(0, 0), (-1, -1)] {
        s.world_mut().move_ctx.travelcc = empty;
        assert_eq!(s.cursor_start("getpos:travel"), hero);
    }
    s.world_mut().move_ctx.travelcc = (40, 3);
    let at = s.cursor_start("getpos:travel");
    assert_eq!((at.x, at.y), (40, 3));
    assert_eq!(s.cursor_start("getpos:call"), hero);
}
