//! Card F2: what gate 2's lanes do together, on levels `mklev` made: a shop's
//! goods bought and sold, a save while he offers, a door a monster's ray breaks
//! and its repair, a death in the shop, and `#chat` to a temple's priest.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_dungeon::room::rtype::{SHOPBASE, TEMPLE};
use nethacked_sim::{ActionAst, SimulationWorld, Tile};
use nethacked_types::{BranchId, Coord, Direction, DoorState};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

use crate::shk_keeper_tests::said;

const AROUND: [(Direction, i32, i32); 8] = [
    (Direction::North, 0, -1),
    (Direction::South, 0, 1),
    (Direction::West, -1, 0),
    (Direction::East, 1, 0),
    (Direction::NorthWest, -1, -1),
    (Direction::NorthEast, 1, -1),
    (Direction::SouthWest, -1, 1),
    (Direction::SouthEast, 1, 1),
];

/// Every monster of the level but its shopkeepers and priests, gone.
fn cleared(mut w: SimulationWorld) -> SimulationWorld {
    for m in w.fmon() {
        let mon = &w.arena.actors[m].mon;
        // one that died while the level was made waits for C's dmonsfree
        let dead = w.arena.actors[m].is_dead;
        if !dead && !mon.isshk && !mon.ispriest {
            w.mongone(m, &mut Vec::new());
        }
    }
    w
}

fn has(w: &SimulationWorld, wanted: fn(i8) -> bool) -> bool {
    w.level.rooms.iter().any(|r| wanted(r.rtype))
}

/// The first level 2, by seed, that `mklev` gave a shop: the hero came down
/// its stairs.
fn shop_level() -> SimulationWorld {
    for seed in 1..100 {
        let mut w = one_hero::new(seed);
        let (down, hero) = (w.level.stairs_down, w.player_id);
        w.arena.actors[hero].coord = down;
        w.step_player_action(ActionAst::Descend);
        if has(&w, |t| t >= SHOPBASE) {
            return cleared(w);
        }
    }
    panic!("no shop in 100 seeds");
}

/// The first level below the eighth, by seed, that `mklev` gave a temple. The
/// stairs end at a special level above it, so it is made where it lies.
fn temple_level() -> SimulationWorld {
    for seed in 1..100 {
        for depth in 9..16 {
            let mut w = one_hero::new(seed);
            w.depth = depth;
            w.unpack_or_generate_level(BranchId::DungeonsOfDoom, depth);
            if has(&w, |t| t == TEMPLE) {
                return cleared(w);
            }
        }
    }
    panic!("no temple in 100 seeds");
}

fn shop() -> (SimulationWorld, ActorId) {
    let w = shop_level();
    let shk = w
        .fmon()
        .into_iter()
        .find(|&m| w.arena.actors[m].mon.isshk)
        .expect("a shop has its keeper");
    (w, shk)
}

/// The squares of the keeper's post and of his door.
fn post_and_door(w: &SimulationWorld, shk: ActorId) -> (Coord, Coord) {
    let e = w.arena.actors[shk].mon.eshk.as_ref().unwrap();
    let at = |x: i16, y: i16| Coord::new_unchecked(x as usize, y as usize);
    (at(e.shk.x, e.shk.y), at(e.shd.x, e.shd.y))
}

/// The lightest of his goods that lies alone, and a free floor square of the
/// shop beside it with the step from there onto it.
fn goods(w: &SimulationWorld, shk: ActorId) -> (ItemId, Coord, Direction) {
    let (post, door) = post_and_door(w, shk);
    let free = |c: Coord| c != post && c != door && w.arena.actors.values().all(|a| a.coord != c);
    let beside = |to: Coord| {
        AROUND.iter().find_map(|&(d, dx, dy)| {
            let c = Coord::new((to.x as i32 - dx) as usize, (to.y as i32 - dy) as usize)?;
            (free(c) && w.clone().costly_spot(c)).then_some((c, d))
        })
    };
    let on_floor = w.arena.items.iter().filter_map(|(id, i)| match i.location {
        ItemLocation::Floor(c) => Some((id, c)),
        _ => None,
    });
    on_floor
        .filter(|&(id, c)| free(c) && w.arena.items_at_floor(c) == [id] && w.saleable(shk, id))
        .filter(|&(_, c)| w.clone().costly_spot(c))
        .filter_map(|(id, c)| beside(c).map(|(from, d)| (id, from, d)))
        .min_by_key(|&(id, ..)| w.arena.items[id].weight)
        .expect("goods on their own")
}

/// The coins in `mon`'s pack.
fn coins(w: &SimulationWorld, mon: ActorId) -> u32 {
    let gold = w.minvent(mon).into_iter();
    gold.filter(|&o| w.arena.items[o].name == "gold piece")
        .map(|o| w.arena.items[o].quantity)
        .sum()
}

/// The hero, with 5000 zorkmids, steps onto one of the goods, and what was
/// said.
// C's `teleds` ends in `spoteffects`: she is put beside the thing, in the
// shop, and walks onto it
fn enters_shop() -> (SimulationWorld, ActorId, ItemId, Vec<String>) {
    let (mut w, shk) = shop();
    let (obj, from, step) = goods(&w, shk);
    w.player_gold = 5000;
    let mut events = Vec::new();
    w.teleds(from, &mut events);
    let mut lines = said(&events);
    lines.extend(said(&w.step_player_action(ActionAst::Move(step))));
    (w, shk, obj, lines)
}

/// The bill's total.
fn owed(w: &SimulationWorld, shk: ActorId) -> i64 {
    let e = w.arena.actors[shk].mon.eshk.as_ref().unwrap();
    e.bill.iter().map(|b| b.price * b.bquan).sum()
}

/// `#pay`, taking the first row of each menu.
fn pay(w: &mut SimulationWorld) -> Vec<String> {
    let mut lines = said(&w.step_player_action(ActionAst::Pay));
    while let Some(q) = w.pending_question() {
        assert_eq!(q.text, "Pay for which items?");
        let pick = Reply::Picks(vec![(0, 0)]);
        lines.extend(said(&w.step_player_action(ActionAst::Answer(pick))));
    }
    lines
}

fn drop_it(w: &mut SimulationWorld, obj: ItemId) -> Vec<String> {
    let idx = w.invent().iter().position(|&i| i == obj).unwrap();
    said(&w.step_player_action(ActionAst::Drop(idx)))
}

fn save_and_load(w: &SimulationWorld) -> SimulationWorld {
    let json = w.to_save_json().unwrap();
    SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap()
}

// C: shk.c u_entered_shop, addtobill, dopay, sellobj; save.c saveshk
#[test]
fn a_purchase_and_a_sale_in_a_generated_shop_move_the_coins_both_ways() {
    let (mut w, shk, obj, entered) = enters_shop();
    assert!(entered.iter().any(|l| l.contains("Welcome")), "{entered:?}");
    w.step_player_action(ActionAst::PickUp);
    assert!(w.arena.items[obj].obj.unpaid);
    let (price, till) = (owed(&w, shk), coins(&w, shk));
    assert!(price > 0);
    let lines = pay(&mut w);
    assert!(!w.arena.items[obj].obj.unpaid, "{lines:?}");
    assert_eq!(owed(&w, shk), 0);
    assert_eq!(i64::from(w.player_gold), 5000 - price);
    assert_eq!(i64::from(coins(&w, shk)), i64::from(till) + price);

    let (purse, till) = (w.player_gold, coins(&w, shk));
    drop_it(&mut w, obj);
    let ask = w.pending_question().expect("an offer").text;
    let offer: u32 = ask
        .split_whitespace()
        .find_map(|word| word.parse().ok())
        .expect("a sum");
    assert!(ask.ends_with("Sell it?"), "{ask}");
    let back = save_and_load(&w);
    assert_eq!(back.pending_question().map(|q| q.text), Some(ask));
    let sold: Vec<_> = [w, back]
        .into_iter()
        .map(|mut w| {
            let lines = said(&w.step_player_action(ActionAst::Answer(Reply::Yes)));
            assert_eq!(w.player_gold, purse + offer, "{lines:?}");
            assert_eq!(coins(&w, shk), till - offer);
            assert!(!w.arena.items[obj].obj.unpaid && !w.arena.items[obj].obj.no_charge);
            lines
        })
        .collect();
    assert_eq!(sold[0], sold[1]);
}

/// The hero out of the shop and far from it, and his door shut.
fn shut_out(w: &mut SimulationWorld, shk: ActorId) -> (Coord, Coord) {
    let (post, door) = post_and_door(w, shk);
    let room = w.level.roomno(post);
    let far = (0..21)
        .flat_map(|y| (0..80).map(move |x| Coord::new_unchecked(x, y)))
        .find(|&c| {
            *w.level.get_tile(c) == Tile::Room
                && w.level.roomno(c) != room
                && c.x.abs_diff(door.x) > 8
        })
        .expect("a floor far off");
    w.teleds(far, &mut Vec::new());
    let shut = Tile::Door {
        state: DoorState::Closed,
        trapped: false,
    };
    w.level.set_tile(door, shut);
    w.vision_recalc();
    (post, door)
}

// C: zap.c zap_over_floor; shk.c add_damage, shk_move, shk_fixes_damage
#[test]
fn a_monsters_ray_breaks_a_generated_shops_door_and_the_keeper_mends_it() {
    const LIGHTNING: i32 = 5;
    let (mut w, shk) = shop();
    let (post, door) = shut_out(&mut w, shk);
    let (dx, dy) = (post.x as i32 - door.x as i32, post.y as i32 - door.y as i32);
    let outside =
        Coord::new_unchecked((door.x as i32 - dx) as usize, (door.y as i32 - dy) as usize);
    w.buzz(-30 - LIGHTNING, 6, outside, dx, dy, &mut Vec::new());
    let damage: Vec<_> = w
        .level
        .damagelist
        .iter()
        .map(|d| (d.place, d.cost))
        .collect();
    assert_eq!(damage, [(door, 0)]);
    assert!(matches!(
        w.level.get_tile(door),
        Tile::Door {
            state: DoorState::Broken,
            ..
        }
    ));
    for _ in 0..60 {
        if w.level.damagelist.is_empty() {
            break;
        }
        w.step_player_action(ActionAst::Wait);
    }
    assert!(w.level.damagelist.is_empty(), "he mends it");
    assert!(matches!(
        w.level.get_tile(door),
        Tile::Door {
            state: DoorState::Closed,
            ..
        }
    ));
}

// C: end.c really_done; shk.c paybill, inherits, set_repo_loc
#[test]
fn the_keeper_of_a_generated_shop_takes_the_pack_of_a_hero_who_dies_there() {
    let (mut w, shk, obj, _) = enters_shop();
    w.step_player_action(ActionAst::PickUp);
    assert!(w.arena.items[obj].obj.unpaid);
    for id in w.minvent(shk) {
        if w.arena.items[id].name != "gold piece" {
            w.arena.items.remove(id); // no wand of his kills her
        }
    }
    w.arena.actors[shk].is_peaceful = false;
    let (hero, till) = (w.player_id, coins(&w, shk));
    let mut lines = Vec::new();
    for _ in 0..200 {
        w.arena.actors[hero].hp = 1;
        lines = said(&w.step_menu_requested(ActionAst::Search));
        if w.game_end().is_some() {
            break;
        }
    }
    assert!(w.game_end().is_some());
    let takes = lines
        .iter()
        .any(|l| l.ends_with("takes all your possessions."));
    assert!(takes, "{lines:?}");
    assert_eq!((w.player_gold, owed(&w, shk)), (0, 0));
    assert_eq!(coins(&w, shk), till + 5000);
    // her things stay in her pack: `finish_paybill`'s `drop_upon_death`, which
    // lays them at `repo`, is the bones' (M8)
    let (heir, at) = w.hero_rooms.repo.expect("where her things go");
    assert_eq!(heir, shk);
    assert!(w.clone().costly_spot(at), "inside his shop");
}

// C: mkroom.c mktemple, priest.c priestini, priest_talk, minion.c bribe
#[test]
fn chatting_to_the_priest_of_a_generated_temple_asks_for_a_contribution() {
    let mut w = temple_level();
    let priest = w
        .fmon()
        .into_iter()
        .find(|&m| w.arena.actors[m].mon.ispriest)
        .expect("a temple has its priest");
    let at = w.arena.actors[priest].coord;
    let (beside, toward) = AROUND
        .iter()
        .find_map(|&(d, dx, dy)| {
            let c = Coord::new((at.x as i32 - dx) as usize, (at.y as i32 - dy) as usize)?;
            (*w.level.get_tile(c) == Tile::Room).then_some((c, d))
        })
        .expect("floor beside him");
    w.teleds(beside, &mut Vec::new());
    assert_eq!(w.arena.actors[priest].coord, at);
    w.player_gold = 3000;
    let mut lines = said(&w.step_player_action(ActionAst::Chat(toward)));
    lines.extend(said(&w.step_player_action(ActionAst::Answer(Reply::Quit))));
    assert!(
        lines[0].ends_with("asks you for a contribution for the temple."),
        "{lines:?}"
    );
    assert_eq!(lines[1], "You refuse.");
    assert_eq!(w.player_gold, 3000);
}
