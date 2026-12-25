//! Card C1: the level's sounds (sounds.c `dosounds`) and `#chat` (sounds.c `dochat`,
//! `domonnoise`).

use nethacked_arena::ActorId;
use nethacked_data::{create_monster_record, MonsterSpeciesId as M};
use nethacked_dungeon::room::rtype::VAULT;
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Coord, Direction, ItemClass};

use crate::elements_tests::{draw, lines};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// A hero on a level whose only special room is a vault she is not in, with no guard about.
fn vault_level() -> SimulationWorld {
    let mut w = one_hero::new(14);
    let hers = usize::from(w.level.roomno(w.hero_coord()));
    let off = usize::from(ROOMOFFSET);
    let vault = (0..w.level.rooms.len())
        .find(|&i| i + off != hers)
        .expect("a second room");
    w.level.rooms[vault].rtype = VAULT;
    w.level.flags = Default::default();
    w.level.flags.has_vault = true;
    w
}

/// sounds.c:238-270: the vault is heard on `rn2(200)` of 0; no guard is about (`gd_sound`),
/// and `rn2(2)` of 0 is the guard's footsteps.
// C: sounds.c dosounds
#[test]
fn a_vault_level_has_the_footsteps_of_a_guard_on_patrol() {
    let mut w = vault_level();
    w.attach_tape(vec![draw("rn2", &[200], 0), draw("rn2", &[2], 0)]);
    let mut events = Vec::new();
    w.dosounds(&mut events);
    assert_eq!(w.tape_left(), 0);
    assert_eq!(
        lines(&events),
        ["You hear the footsteps of a guard on patrol."]
    );
}

/// sounds.c:245-259: `rn2(2)` of 1, the hero outside the vault and no gold in it: someone
/// searching.
// C: sounds.c dosounds
#[test]
fn an_empty_vault_is_someone_searching() {
    let mut w = vault_level();
    w.attach_tape(vec![draw("rn2", &[200], 0), draw("rn2", &[2], 1)]);
    let mut events = Vec::new();
    w.dosounds(&mut events);
    assert_eq!(lines(&events), ["You hear someone searching."]);
}

/// sounds.c:236: no sound draws past the vault's when its `rn2(200)` misses and no other
/// special room is on the level.
// C: sounds.c dosounds
#[test]
fn a_vault_unheard_is_one_draw() {
    let mut w = vault_level();
    w.attach_tape(vec![draw("rn2", &[200], 7)]);
    let mut events = Vec::new();
    w.dosounds(&mut events);
    assert_eq!(w.tape_left(), 0);
    assert!(lines(&events).is_empty());
}

/// A monster of `species` east of the hero.
fn beside(w: &mut SimulationWorld, species: M) -> ActorId {
    let h = w.hero_coord();
    let at = Coord::new_unchecked(h.x + 1, h.y);
    let rec = create_monster_record(species, at, &mut w.rng.clone());
    w.arena.spawn_actor(rec)
}

/// sounds.c:730: a shopkeeper's chat is `shk_chat`.
// C: sounds.c domonnoise
#[test]
fn chat_to_a_shopkeeper_is_shk_chat() {
    let mut w = one_hero::new(11);
    let shk = beside(&mut w, M::SHOPKEEPER);
    w.arena.actors[shk].mon.isshk = true;
    w.arena.actors[shk].mon.eshk = Some(Default::default());
    let ev = w.step_player_action(ActionAst::Chat(Direction::East));
    // C shk.c shk_chat: a keeper with little gold
    let said = lines(&ev);
    assert!(
        said.iter()
            .any(|l| l.ends_with(" complains that business is bad.")),
        "{said:?}"
    );
}

/// sounds.c:722: a priest's chat is `priest_talk`.
// C: sounds.c domonnoise
#[test]
fn chat_to_a_priest_is_priest_talk() {
    let mut w = one_hero::new(11);
    let priest = beside(&mut w, M::ALIGNED_CLERIC);
    w.arena.actors[priest].mon.ispriest = true;
    let ev = w.step_player_action(ActionAst::Chat(Direction::East));
    // C priest.c priest_talk: a priest out of his temple is cranky, in one of three lines
    const CRANKY: [&str; 3] = [
        "\"Thou wouldst have words, eh?  I'll give thee a word or two!\"",
        "\"Talk?  Here is what I have to say!\"",
        "\"Pilgrim, I would speak no longer with thee.\"",
    ];
    let said = lines(&ev);
    assert!(
        said.iter().any(|l| CRANKY.contains(&l.as_str())),
        "{said:?}"
    );
}

/// sounds.c:1170-1175: a vault guard asks the hero to follow him, and to drop her gold first.
// C: sounds.c domonnoise
#[test]
fn chat_to_a_guard_asks_her_to_follow() {
    let mut w = one_hero::new(11);
    beside(&mut w, M::GUARD);
    let gold = w
        .invent()
        .iter()
        .any(|&o| w.arena.items[o].class == ItemClass::Coin);
    let events = w.step_player_action(ActionAst::Chat(Direction::East));
    let want = if gold {
        "\"Please drop that gold and follow me.\""
    } else {
        "\"Please follow me.\""
    };
    assert!(
        lines(&events).iter().any(|l| l == want),
        "{:?}",
        lines(&events)
    );
}

/// sounds.c:1311-1324: chatting up, down or to oneself takes no monster.
// C: sounds.c dochat
#[test]
fn chat_to_nobody() {
    let mut w = one_hero::new(11);
    let events = w.step_player_action(ActionAst::Chat(Direction::None));
    assert_eq!(
        lines(&events),
        ["Talking to yourself is a bad habit for a dungeoneer."]
    );
    let events = w.step_player_action(ActionAst::Chat(Direction::Up));
    assert_eq!(lines(&events), ["They won't hear you up there."]);
}
