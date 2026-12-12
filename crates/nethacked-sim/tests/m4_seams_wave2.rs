//! M4's seams for wave 2 (card X2): the hero's list in C's order, the
//! pending question and the weld check's knowledge.
use nethacked_arena::ItemLocation;
use nethacked_data::{create_item_record, ItemKindId as K};
use nethacked_sim::{ActionAst, Buc, SimulationWorld};

fn world() -> SimulationWorld {
    SimulationWorld::new_with_seed(9)
}

#[test]
fn invent_without_letters_is_the_arena_order() {
    let sim = world();
    let arena_order = sim.arena.items_carried_by(sim.player_id);
    assert!(arena_order.len() > 2);
    assert!(arena_order
        .iter()
        .all(|id| sim.arena.items[*id].obj.invlet == '\0'));
    assert_eq!(sim.invent(), arena_order);
    // the letter is today's: the position
    let letters: String = arena_order.iter().map(|id| sim.inv_letter(*id)).collect();
    assert!(letters.starts_with("abc"));
}

#[test]
fn invent_sorts_lowercase_before_uppercase_and_gold_first() {
    let mut sim = world();
    let at = ItemLocation::CarriedBy(sim.player_id);
    let mut ids = sim.arena.items_carried_by(sim.player_id);
    while ids.len() < 6 {
        let id = sim
            .arena
            .spawn_item(create_item_record(K::DAGGER, at.clone(), Buc::Uncursed));
        ids.push(id);
    }
    // C inv_rank: the letter's code with bit 040 flipped.
    for (id, letter) in ids.iter().zip(['B', 'a', 'Z', '$', 'c']) {
        sim.arena.items[*id].obj.invlet = letter;
    }
    let bare = &ids[5..];
    let letters = |sim: &SimulationWorld| -> Vec<char> {
        let order = sim.invent();
        order
            .iter()
            .map(|id| sim.arena.items[*id].obj.invlet)
            .collect()
    };
    // a letterless object ranks 040: after gold, before every letter
    let mut want = vec!['$'];
    want.extend(bare.iter().map(|_| '\0'));
    want.extend(['a', 'c', 'B', 'Z']);
    assert_eq!(letters(&sim), want);
    // and the letterless keep their arena order
    let order = sim.invent();
    let tail: Vec<_> = order
        .iter()
        .filter(|id| bare.contains(id))
        .copied()
        .collect();
    assert_eq!(tail, bare);
}

#[test]
fn an_action_index_is_an_index_into_invent() {
    let mut sim = world();
    let ids = sim.arena.items_carried_by(sim.player_id);
    // the first arena object gets the last letter
    sim.arena.items[ids[0]].obj.invlet = 'z';
    for (i, id) in ids.iter().enumerate().skip(1) {
        sim.arena.items[*id].obj.invlet = (b'a' + i as u8) as char;
    }
    let first = sim.invent()[0];
    assert_ne!(first, ids[0]);
    sim.step_player_action(ActionAst::Drop(0));
    assert_eq!(
        sim.arena.items[first].location,
        nethacked_arena::ItemLocation::Floor(sim.hero_coord())
    );
    assert_eq!(
        sim.arena.items[ids[0]].location,
        nethacked_arena::ItemLocation::CarriedBy(sim.player_id)
    );
}
