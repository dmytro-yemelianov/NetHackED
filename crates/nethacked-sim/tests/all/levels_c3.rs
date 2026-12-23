//! Card C3: the insults of the quest pager against C's traces, the message of a level file, and
//! the invocation on the level C's code makes.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::{ActionAst, RitualProgress};
use nethacked_data::{create_item_record, ItemKindId as K, MonsterSpeciesId as Pm};
use nethacked_sim::oracle::{self, Draw, TraceEvent};
use nethacked_sim::world::SimulationWorld;
use nethacked_types::{BranchId, Buc, Coord};

use crate::elements_tests::{lines, naked};

/// The insults of a trace: the draws of `cuss` and of the pager's Lua state, and C's lines.
fn insults(name: &str) -> Vec<(Vec<Draw>, Vec<String>)> {
    let mut all = Vec::new();
    let mut draws: Vec<Draw> = Vec::new();
    let mut said = None;
    for event in oracle::load(name).events {
        match event {
            TraceEvent::Rng(d) => {
                if let Some(said) = said.take() {
                    all.push((std::mem::take(&mut draws), said));
                }
                let own = ["cuss ", "nhl_rn2 ", "com_pager_core "];
                if !own.iter().any(|f| d.site.starts_with(f)) {
                    draws.clear();
                    continue;
                }
                let last = d.site.starts_with("com_pager_core ");
                draws.push(d);
                if last {
                    said = Some(Vec::new());
                }
            }
            TraceEvent::Msg(line) => {
                if let Some(said) = &mut said {
                    said.push(line);
                }
            }
            _ => {}
        }
    }
    all
}

/// Each insult of the trace, said by a `species` with C's draws, all of them used.
fn insults_agree(name: &str, species: Pm) -> usize {
    let insults = insults(name);
    for (draws, said) in &insults {
        let mut w = naked();
        let ptr = w
            .ruleset
            .monsters
            .iter()
            .position(|m| m.id == Some(species));
        let at = Coord::new_unchecked(w.arena.actors[w.player_id].coord.x + 1, 4);
        let flags = nethacked_sim::mon_types::MmFlags::NO_MINVENT;
        let mon = w.makemon(ptr, Some(at), flags, &mut Vec::new()).unwrap();
        w.arena.actors[mon].is_peaceful = false;
        w.attach_tape(draws.clone());
        let mut events = Vec::new();
        w.cuss(mon, &mut events);
        assert_eq!(w.tape_left(), 0, "{name}: {draws:?}");
        assert_eq!(&lines(&events), said, "{name}");
    }
    insults.len()
}

// C: wizard.c cuss, questpgr.c com_pager_core, dat/nhlib.lua
#[test]
fn a_demons_insults_are_cs() {
    assert_eq!(insults_agree("demon-cuss", Pm::IMP), 9);
}

// C: wizard.c cuss, questpgr.c com_pager_core, dat/nhlib.lua
#[test]
fn an_angels_threats_are_cs() {
    assert_eq!(insults_agree("angel-cuss", Pm::ANGEL), 11);
}

// C: sp_lev.c lspo_message, questpgr.c deliver_splev_message
#[test]
fn the_message_of_a_level_file_waits_for_the_hero() {
    let mut w = SimulationWorld::new_with_seed(3);
    let mut events = Vec::new();
    let text = r#"des.message("Welcome, %p.") des.message("You %x a level.")"#;
    w.load_level_text("t.lua", Some(text), &mut events).unwrap();
    let ours = |e: &[nethacked_sim::events::GameEvent]| {
        let told = lines(e);
        told.iter()
            .filter(|l| l.contains("Welcome") || l.contains("a level."))
            .count()
    };
    assert_eq!(ours(&events), 0, "not before she arrives");
    w.deliver_splev_message(&mut events);
    let name = w.arena.actors[w.player_id].name.clone();
    assert_eq!(ours(&events), 2);
    assert!(lines(&events).contains(&format!("Welcome, {name}.")));
    assert!(lines(&events).contains(&"You see a level.".to_owned()));
}

fn carries(w: &mut SimulationWorld, kind: K) -> ItemId {
    let item = create_item_record(kind, ItemLocation::CarriedBy(w.player_id), Buc::Blessed);
    w.arena.spawn_item(item)
}

fn place_in_pack(w: &SimulationWorld, item: ItemId) -> usize {
    let carried = w.arena.items_carried_by(w.player_id);
    carried.iter().position(|&id| id == item).unwrap()
}

/// The bell, the candelabrum and the book on the vibrating square of a new game's level, or a
/// step beside it; then the way down.
fn ritual(seed: u64, on_the_square: bool) -> (RitualProgress, usize) {
    let mut w = SimulationWorld::new_with_seed(seed);
    let above = w.dungeon.topology.sanctum_level.dlevel as usize - 1;
    (w.current_branch, w.depth) = (BranchId::Gehennom, above);
    w.vibrating_square = None;
    w.unpack_or_generate_level(BranchId::Gehennom, above);
    let hero = w.player_id;
    w.arena.actors.retain(|id, _| id == hero);
    let at = w.vibrating_square.expect("the level chose a square");
    assert!(w.level.get_tile(at).is_passable(), "{at:?}");
    let around = [(-1, 0), (1, 0), (0, -1), (0, 1)].map(|(x, y): (isize, isize)| {
        Coord::new_unchecked(at.x.wrapping_add_signed(x), at.y.wrapping_add_signed(y))
    });
    let beside = around
        .into_iter()
        .find(|c| w.level.get_tile(*c).is_passable());
    let here = if on_the_square { at } else { beside.unwrap() };
    let bell = carries(&mut w, K::BELL_OF_OPENING);
    let candelabrum = carries(&mut w, K::CANDELABRUM_OF_INVOCATION);
    let book = carries(&mut w, K::SPE_BOOK_OF_THE_DEAD);
    w.arena.items[bell].enchantment = 3;
    w.arena.items[candelabrum].enchantment = 7;
    let stands = |w: &mut SimulationWorld| {
        w.arena.actors.retain(|id, _| id == hero);
        w.arena.actors[hero].coord = here;
    };
    for item in [bell, candelabrum] {
        stands(&mut w);
        let i = place_in_pack(&w, item);
        w.step_player_action(ActionAst::Apply(i));
    }
    stands(&mut w);
    let i = place_in_pack(&w, book);
    w.step_player_action(ActionAst::Read(i));
    stands(&mut w);
    let progress = w.ritual_progress;
    w.step_player_action(ActionAst::Descend);
    (progress, w.depth - above)
}

// C: mkmaze.c pick_vibrasquare_location; hack.c invocation_pos; spell.c deadbook
#[test]
fn the_ritual_is_done_on_the_square_that_the_level_chose() {
    for seed in [1, 2, 3] {
        assert_eq!(ritual(seed, true), (RitualProgress::SanctumOpened, 1));
        let (progress, down) = ritual(seed, false);
        assert!(progress != RitualProgress::SanctumOpened && down == 0);
    }
}
