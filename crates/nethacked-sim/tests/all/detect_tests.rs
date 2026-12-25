//! What magic detection finds, what of it stays on the map, and who reads it
//! there (C detect.c; card D1 of M7b).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::ItemKindId as K;
use nethacked_sim::question::{MagicAsk, PendingQuestion};
use nethacked_sim::{ActionAst, Attr, Buc, Coord, SimulationWorld, Tile};
use nethacked_types::{TrapRecord, TrapType};

#[path = "support/pack_hero.rs"]
mod pack_hero;
use pack_hero::{act, call_nothing, carry_spe, hero, index, new_object};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// Out of her sight, behind stone.
const FAR: Coord = Coord::new_unchecked(30, 5);

fn far_hero(kind: K) -> (SimulationWorld, ItemId) {
    let mut w = hero();
    w.level.set_tile(FAR, Tile::Room);
    let id = new_object(&mut w, kind, ItemLocation::Floor(FAR), Buc::Uncursed, 0);
    (w, id)
}

fn read(w: &mut SimulationWorld, kind: K, buc: Buc) -> Vec<String> {
    let id = carry_spe(w, kind, buc, 0);
    let item = index(w, id);
    act(w, ActionAst::Read(item))
}

/// Ends the look about the map, which the lines before it led to.
fn leave_the_map(w: &mut SimulationWorld) {
    let browses = matches!(&w.pending, Some(PendingQuestion::Magic(q))
        if matches!(q.ask, MagicAsk::Browse { .. }));
    assert!(browses, "she looks about the map");
    w.step_player_action(ActionAst::Answer(Reply::Quit));
    call_nothing(w);
}

// C: read.c seffect_gold_detection; detect.c gold_detect
#[test]
fn gold_found_far_away_stays_on_the_map() {
    let (mut w, _) = far_hero(K::GOLD_PIECE);
    let said = read(&mut w, K::SCR_GOLD_DETECTION, Buc::Uncursed);
    let greedy = "You feel very greedy, and sense gold!";
    assert!(said.iter().any(|l| l == greedy), "{said:?}");
    leave_the_map(&mut w);
    assert_eq!(w.object_symbol_at(FAR), Some('$'));
    assert!(w.oc_name_known(K::SCR_GOLD_DETECTION));
}

// C: detect.c food_detect, clear_stale_map
#[test]
fn food_that_is_gone_leaves_the_map() {
    let (mut w, ration) = far_hero(K::FOOD_RATION);
    let said = read(&mut w, K::SCR_FOOD_DETECTION, Buc::Uncursed);
    let smells = "Your nose tingles and you smell food.";
    assert!(said.iter().any(|l| l == smells), "{said:?}");
    leave_the_map(&mut w);
    assert_eq!(w.object_symbol_at(FAR), Some('%'));
    w.arena.items[ration].location = ItemLocation::Limbo;
    let said = read(&mut w, K::SCR_FOOD_DETECTION, Buc::Uncursed);
    let lack = "You sense a lack of food nearby.";
    assert!(said.iter().any(|l| l == lack), "{said:?}");
    assert_eq!(w.object_symbol_at(FAR), None);
}

// C: detect.c trap_detect (a confused reader), sense_trap
#[test]
fn a_confused_reader_of_gold_detection_learns_of_traps_and_trapped_boxes() {
    let (mut w, chest) = far_hero(K::CHEST);
    w.arena.items[chest].trapped = true;
    let pit = Coord::new_unchecked(33, 5);
    w.level.set_tile(pit, Tile::Room);
    w.level
        .traps
        .insert(pit, TrapRecord::new(TrapType::Pit, pit));
    w.hero.afflictions.transient.confused = 50;
    let said = read(&mut w, K::SCR_GOLD_DETECTION, Buc::Uncursed);
    assert!(said.iter().any(|l| l == "You feel entrapped."), "{said:?}");
    leave_the_map(&mut w);
    assert!(w.level.traps[&pit].tseen);
    assert!(w.marks_a_trapped_place(FAR) && !w.marks_a_trapped_place(pit));
    // the readers of the mark: the look, and the map of `#terrain`
    assert_eq!(w.trap_lookat(FAR), "trapped chest");
    assert_eq!(w.trap_lookat(pit), "pit");
    w.hero.afflictions.transient.confused = 0;
    let (traps, bare) = (0x3, 0x1); // C TER_MAP | TER_TRP, TER_MAP
    let shows = |w: &SimulationWorld, which| w.reveal_terrain_getglyph(FAR, which).0;
    assert_eq!((shows(&w, traps), shows(&w, bare)), ('^', ' '));
}

// C: detect.c use_crystal_ball, trap_detect
#[test]
fn a_ball_asked_for_nothing_there_is_unclear_and_loses_a_charge() {
    let mut w = hero();
    w.progress.attr_base[Attr::Int.index()] = 25;
    let ball = carry_spe(&mut w, K::CRYSTAL_BALL, Buc::Blessed, 3);
    let item = index(&w, ball);
    let said = act(&mut w, ActionAst::Apply(item));
    let may = "You may look for an object, monster, or special map symbol.";
    assert_eq!(said[0], may);
    let said = act(&mut w, ActionAst::Answer(Reply::Text("Z".into())));
    assert_eq!(said[0], "You peer into the glass orb...");
    assert_eq!(w.arena.items[ball].enchantment, 2);
    assert!(w.oc_name_known(K::CRYSTAL_BALL));
}

// C: cmd.c doterrain; detect.c reveal_terrain
#[test]
fn terrain_shows_the_known_map_and_takes_no_time() {
    let mut w = hero();
    let turn = w.scheduler.turn;
    w.step_player_action(ActionAst::Terrain);
    let said = act(&mut w, ActionAst::Answer(Reply::Picks(vec![(1, 0)])));
    assert_eq!(said[0], "Showing known terrain and traps only...");
    leave_the_map(&mut w);
    assert_eq!(w.scheduler.turn, turn);
}
