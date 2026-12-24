//! The state of an object in a scene is what `doname` would tell the hero, and no more.

use nethacked_agent::scene::SceneTracker;
use nethacked_agent::AgentSession;
use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{create_item_record, ItemKindId as K};
use nethacked_scene::{Buc, ItemState, Lock, Pos, Scene, Wear, WearKind};
use nethacked_sim::ActionAst;
use nethacked_types::{Buc as Blessing, Coord, Tile};

/// A session whose hero is alone in a lit room, a `kind` on the square east of her.
fn with(kind: K) -> (AgentSession, ItemId, Pos) {
    let mut session = AgentSession::new(42).unwrap();
    let w = session.world_mut();
    let (me, hero) = (w.player_id, w.hero_coord());
    w.arena.actors.retain(|id, _| id == me);
    let near = Coord::new(hero.x + 1, hero.y).unwrap();
    w.level.set_tile(near, Tile::Room);
    let floor: Vec<_> = w.arena.items_at_floor(near);
    for id in floor {
        w.arena.destroy_item(id);
    }
    let item = create_item_record(kind, ItemLocation::Floor(near), Blessing::Cursed);
    let item = w.arena.spawn_item(item);
    // seen up close, and nothing else known of it
    let o = &mut w.arena.items[item];
    o.trap_known = false;
    o.obj.dknown = true;
    (o.obj.bknown, o.obj.rknown) = (false, false);
    (o.obj.cknown, o.obj.lknown) = (false, false);
    (session, item, Pos::new(near.x as u16, near.y as u16))
}

fn scene(session: &AgentSession) -> Scene {
    let scene = SceneTracker::new().translate_session(session, &[], &[]);
    assert_eq!(scene.check(), Ok(()));
    scene
}

fn state(session: &AgentSession, at: Pos) -> ItemState {
    let scene = scene(session);
    let objects = scene.cell(at).and_then(|c| c.objects.as_ref());
    objects.expect("it lies there").top.state.clone()
}

#[test]
fn a_box_tells_its_lock_and_trap_once_known() {
    let (mut s, id, at) = with(K::LARGE_BOX);
    let item = &mut s.world_mut().arena.items[id];
    (item.locked, item.trapped) = (true, true);
    assert_eq!(state(&s, at), ItemState::default(), "nothing is known");
    let item = &mut s.world_mut().arena.items[id];
    item.trap_known = true;
    (item.obj.lknown, item.obj.cknown, item.obj.bknown) = (true, true, true);
    let known = ItemState {
        lock: Some(Lock::Locked),
        trapped: true,
        empty: true,
        buc: Some(Buc::Cursed),
        ..ItemState::default()
    };
    assert_eq!(state(&s, at), known);
    let item = &mut s.world_mut().arena.items[id];
    item.locked = false;
    assert_eq!(state(&s, at).lock, Some(Lock::Unlocked));
    s.world_mut().arena.items[id].obj.obroken = true;
    assert_eq!(state(&s, at).lock, Some(Lock::Broken));
}

#[test]
fn wear_takes_the_words_of_the_material() {
    let worn = |kind| {
        let (mut s, id, at) = with(kind);
        let item = &mut s.world_mut().arena.items[id];
        item.erosion = 2;
        item.obj.oeroded2 = 1;
        item.proofed = true;
        let state = state(&s, at);
        assert!(!state.proof, "she does not know it");
        s.world_mut().arena.items[id].obj.rknown = true;
        assert!(self::state(&s, at).proof);
        let words = state.wear.iter().map(|w| (w.how, w.level));
        words.collect::<Vec<_>>()
    };
    let iron = [(WearKind::Rusty, 2), (WearKind::Corroded, 1)];
    assert_eq!(worn(K::LONG_SWORD), iron);
    let leather = [(WearKind::Burnt, 2), (WearKind::Rotted, 1)];
    assert_eq!(worn(K::LEATHER_ARMOR), leather);
}

#[test]
fn a_stack_is_counted_only_up_close() {
    let (mut s, id, at) = with(K::DART);
    let item = &mut s.world_mut().arena.items[id];
    (item.quantity, item.poisoned, item.obj.greased) = (7, true, true);
    let near = ItemState {
        count: Some(7),
        poisoned: true,
        greased: true,
        ..ItemState::default()
    };
    assert_eq!(state(&s, at), near);
    s.world_mut().arena.items[id].obj.dknown = false;
    assert_eq!(state(&s, at), ItemState::default());
}

/// Out of sight the square keeps what she saw; a hallucinating hero is told nothing.
#[test]
fn memory_keeps_the_state_and_hallucination_hides_it() {
    let (mut s, id, at) = with(K::OIL_LAMP);
    s.world_mut().arena.items[id].obj.lamplit = true;
    assert!(state(&s, at).lit);
    s.step(ActionAst::Wait).unwrap();
    let w = s.world_mut();
    let near = Coord::new(at.x as usize, at.y as usize).unwrap();
    let kept = w.level.last_seen[&near].object.as_ref();
    assert!(kept.expect("she remembers it").state.lit);
    w.hero.afflictions.transient.hallucinating = 100;
    assert_eq!(state(&s, at), ItemState::default());
}

/// What is held and what is in the pack tell the same.
#[test]
fn the_hands_and_the_pack_tell_the_state() {
    let (mut s, _, _) = with(K::DART);
    let w = s.world_mut();
    let held = w.uwep().expect("she begins with a weapon in hand");
    w.arena.items[held].obj.bknown = true;
    w.arena.items[held].buc = Blessing::Blessed;
    w.arena.items[held].obj.greased = true;
    let scene = scene(&s);
    let hand = scene.hero.hands.unwrap().main.unwrap();
    assert!(hand.state.greased);
    assert_eq!(hand.state.buc, Some(Buc::Blessed));
    assert!(scene.hud.inventory.iter().any(|i| i.look == hand));
    let none: [Wear; 0] = [];
    assert_eq!(hand.state.wear, none);
}

// C: pickup.c use_container (`gc.current_container`)
#[test]
fn the_box_she_looks_into_has_its_lid_up() {
    let (mut session, chest, at) = with(K::CHEST);
    let w = session.world_mut();
    let here = Coord::new(at.x.into(), at.y.into()).unwrap();
    let me = w.player_id;
    w.arena.actors[me].coord = here;
    assert!(!state(&session, at).open);
    session.world_mut().step_player_action(ActionAst::Loot);
    assert_eq!(session.world().looted(), Some(chest));
    assert!(state(&session, at).open);
    let quit = ActionAst::Answer(nethacked_core::Reply::Quit);
    session.world_mut().step_player_action(quit);
    assert!(!state(&session, at).open);
}
