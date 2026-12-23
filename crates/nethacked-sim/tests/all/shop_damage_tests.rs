//! Card S2: the damage to a shop, its repair and who pays (C shk.c `add_damage`,
//! `shk_fixes_damage`, `repair_damage`, `fix_shop_damage`, `pay_for_damage`, `shopdig`;
//! dig.c `watch_dig`; dokick.c `impact_drop`). The traces shop-dwarf, shop-giant and
//! shop-striking reach a repair, and shop-striking pays for a door, but their replays stop
//! before it (`oracle_shops` STOPS): that payment is called here on the trace's world with its
//! draws. The rest is called with the arguments of C's callers, in the store of
//! `shk_keeper_tests` (x 19-23, y 3-5, its door at (21,6)).

#[path = "support/made.rs"]
mod support_made;
use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::{create_item_record, create_monster_record, ItemKindId as K};
use nethacked_data::{MonsterSpeciesId as M, RoleId, WornMask};
use nethacked_sim::mon_types::{DoorTools, MMove};
use nethacked_sim::oracle::{self, Loader, TraceEvent};
use nethacked_sim::question::PendingQuestion;
use nethacked_sim::sight::UTrapType;
use nethacked_sim::{ActionAst, DoorState, SimulationWorld, Tile};
use nethacked_types::{Alignment, BranchId, Buc, Coord, Direction, TrapType};

use super::shk_keeper_tests::{empty_spot, eshk, keeper_at_post, said, DOOR, POST};

const fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// A gap in the store's east wall, beside its floor (23,3), (23,4) and (23,5).
const GAP: Coord = at(24, 4);

/// The draws of a call in C's order: function, argument, result.
fn tape(w: &mut SimulationWorld, draws: &[(&str, i64, i64)]) {
    let draw = |(func, arg, result): &(&str, i64, i64)| nethacked_sim::oracle::Draw {
        func: (*func).into(),
        args: vec![*arg],
        result: *result,
        site: String::new(),
    };
    w.attach_tape(draws.iter().map(draw).collect());
}

fn door(state: DoorState) -> Tile {
    Tile::Door {
        state,
        trapped: false,
    }
}

/// Damage at `c`, whose square is then `now`, long enough ago to be mended.
fn old_damage(w: &mut SimulationWorld, c: Coord, now: Tile) {
    w.add_damage(c, 0);
    w.level.set_tile(c, now);
    w.level.damagelist[0].when -= 5; // REPAIR_DELAY, mextra.h:113
}

fn put(w: &mut SimulationWorld, kind: K, c: Coord) -> ItemId {
    let rec = create_item_record(kind, ItemLocation::Floor(c), Buc::Uncursed);
    w.arena.spawn_item(rec)
}

fn fixes(w: &mut SimulationWorld, shk: ActorId) -> Vec<String> {
    let mut events = Vec::new();
    w.shk_fixes_damage(shk, &mut events);
    said(&events)
}

// C: shk.c add_damage
#[test]
fn damage_is_kept_once_a_square_and_a_door_only_if_it_is_the_entrance() {
    let (mut w, shk) = keeper_at_post();
    let turn = w.scheduler.turn as i64;
    w.add_damage(GAP, 10);
    w.add_damage(DOOR, 400);
    w.level.damagelist[1].when -= 3;
    w.add_damage(GAP, 5);
    let list: Vec<_> = (w.level.damagelist.iter())
        .map(|d| (d.place, d.cost, d.when))
        .collect();
    // the newest square first; a second blow adds its cost and its time
    assert_eq!(list, [(DOOR, 400, turn), (GAP, 15, turn)]);
    w.level.damagelist.clear();
    eshk(&mut w, shk).shd.x += 1;
    w.add_damage(DOOR, 400);
    assert!(w.level.damagelist.is_empty(), "not a real shop entrance");
}

// C: shk.c repairable_damage, repair_damage, shk_fixes_damage
#[test]
fn the_keeper_mends_his_broken_door_five_turns_later() {
    let (mut w, shk) = keeper_at_post();
    old_damage(&mut w, DOOR, door(DoorState::Broken));
    w.level.damagelist[0].when += 1;
    assert!(fixes(&mut w, shk).is_empty(), "too soon to fix it");
    w.level.damagelist[0].when -= 1;
    let hero = w.player_id;
    let from = std::mem::replace(&mut w.arena.actors[hero].coord, DOOR);
    assert!(fixes(&mut w, shk).is_empty(), "the hero is in the way");
    w.arena.actors[hero].coord = from;
    assert_eq!(
        fixes(&mut w, shk),
        [
            "Holmavik whispers an incantation.",
            "Suddenly, the shop door reappears!"
        ]
    );
    assert_eq!(*w.level.get_tile(DOOR), door(DoorState::Closed));
    assert!(w.level.damagelist.is_empty());
}

// C: shk.c shk_move, shk_fixes_damage
#[test]
fn the_keeper_mends_his_shop_when_he_moves() {
    let (mut w, shk) = keeper_at_post();
    old_damage(&mut w, GAP, door(DoorState::NoDoor));
    let mut events = Vec::new();
    w.shk_move(shk, &mut events);
    assert!(matches!(w.level.get_tile(GAP), Tile::Wall { .. }));
    assert_eq!(
        said(&events)[..2],
        [
            "Holmavik whispers an incantation.",
            "Suddenly, a section of the wall closes up!"
        ]
    );
}

// C: dig.c mdig_tunnel, shk.c add_damage, repair_damage
#[test]
fn a_wall_that_a_dwarf_dug_is_mended_once_he_is_gone() {
    let (mut w, shk) = keeper_at_post();
    let dwarf = create_monster_record(M::DWARF, GAP, &mut w.rng.clone());
    let dwarf = w.arena.spawn_actor(dwarf);
    let can = DoorTools {
        tunnel: true,
        unlock: false,
        open: false,
    };
    w.postmov(dwarf, at(25, 4), MMove::Moved, 0, can, &mut Vec::new());
    assert_eq!(*w.level.get_tile(GAP), door(DoorState::NoDoor));
    assert_eq!(w.level.damagelist.len(), 1);
    w.level.damagelist[0].when -= 5;
    assert!(fixes(&mut w, shk).is_empty(), "he is in the way");
    w.arena.actors.remove(dwarf);
    assert_eq!(fixes(&mut w, shk).len(), 2);
    assert!(matches!(w.level.get_tile(GAP), Tile::Wall { .. }));
}

/// The litter goes to the first square inside the shop after `rn2(9)`, of the nine around
/// the gap by rows: 0, 3 and 6 are the shop's floor.
// C: shk.c litter_getpos, litter_scatter
#[test]
fn what_lies_in_the_gap_goes_into_the_shop_and_off_the_bill() {
    let (mut w, shk) = keeper_at_post();
    old_damage(&mut w, GAP, door(DoorState::NoDoor));
    let billed = put(&mut w, K::AXE, GAP);
    let bo_id = eshk(&mut w, shk).bill[0].bo_id;
    let axe = &mut w.arena.items[billed].obj;
    (axe.o_id, axe.unpaid) = (bo_id, true);
    let boulder = put(&mut w, K::BOULDER, GAP);
    let dagger = put(&mut w, K::DAGGER, GAP);
    // the top of the pile first; the boulder merges into the wall without a draw
    tape(&mut w, &[("rn2", 9, 0), ("rn2", 9, 4)]);
    fixes(&mut w, shk);
    assert_eq!(w.tape_left(), 0);
    let floor = |c| ItemLocation::Floor(c);
    assert_eq!(w.arena.items[dagger].location, floor(at(23, 4)));
    assert_eq!(w.arena.items[billed].location, floor(at(23, 5)));
    assert!(w.arena.items.get(boulder).is_none());
    assert!(!w.arena.items[billed].obj.unpaid);
    assert_eq!(eshk(&mut w, shk).billct(), 0);
}

// C: shk.c repair_damage
#[test]
fn a_seen_web_vanishes_and_its_floor_needs_no_repair() {
    let (mut w, shk) = keeper_at_post();
    let c = empty_spot(&w);
    old_damage(&mut w, c, Tile::Room);
    let web = nethacked_types::TrapRecord {
        tseen: true,
        ..nethacked_types::TrapRecord::new(TrapType::Web, c)
    };
    w.level.traps.insert(c, web);
    let lines = fixes(&mut w, shk);
    assert_eq!(lines[1..], ["The web vanishes."]);
    assert!(w.level.traps.is_empty());
    assert_eq!(*w.level.get_tile(c), Tile::Room);
}

// C: shk.c repair_damage: a land mine and a bear trap go into his pack
#[test]
fn the_keeper_keeps_the_trap_he_removes() {
    for (ttyp, kind, object, trap_name) in [
        (TrapType::BearTrap, K::BEARTRAP, "beartrap", "bear trap"),
        (TrapType::Landmine, K::LAND_MINE, "land mine", "land mine"),
    ] {
        for near in [true, false] {
            let (mut w, shk) = keeper_at_post();
            let shk_at = w.arena.actors[shk].coord;
            let beside =
                |c: &Coord| near == (c.x.abs_diff(shk_at.x) <= 1 && c.y.abs_diff(shk_at.y) <= 1);
            let mut floor = (19..=23).flat_map(|x| (3..=5).map(move |y| at(x, y)));
            let free = |c: &Coord| *c != shk_at && w.arena.items_at_floor(*c).is_empty();
            let c = floor.find(|c| beside(c) && free(c)).unwrap();
            old_damage(&mut w, c, Tile::Room);
            let trap = nethacked_types::TrapRecord {
                tseen: true,
                ..nethacked_types::TrapRecord::new(ttyp, c)
            };
            w.level.traps.insert(c, trap);
            let lines = fixes(&mut w, shk);
            let want = match near {
                true => format!("Holmavik untraps a {object}."),
                false => format!("The {trap_name} vanishes."),
            };
            assert_eq!(lines[1..], [want]);
            let pack = w.arena.items_carried_by(shk);
            assert!(pack.iter().any(|&i| w.otyp(i) == Some(kind)));
        }
    }
}

// C: shk.c shk_fixes_damage, repair_damage
#[test]
fn a_blind_hero_feels_or_hears_the_wall_close() {
    let (mut w, shk) = keeper_at_post();
    let hero = w.player_id;
    w.hero.afflictions.transient.blinded = 50;
    w.vision_recalc();
    old_damage(&mut w, GAP, door(DoorState::NoDoor));
    assert_eq!(
        fixes(&mut w, shk),
        [
            "You hear someone muttering an incantation.",
            "You feel more claustrophobic than before."
        ]
    );
    // out of the shop: one time in ten
    w.arena.actors[hero].coord = at(21, 8);
    for (roll, heard) in [(1, false), (0, true)] {
        old_damage(&mut w, GAP, door(DoorState::NoDoor));
        tape(&mut w, &[("rn2", 10, roll)]);
        let lines = fixes(&mut w, shk);
        assert_eq!(w.tape_left(), 0);
        let acoustics = "The dungeon acoustics noticeably change.".to_string();
        assert_eq!(lines.contains(&acoustics), heard, "{lines:?}");
    }
}

// C: shk.c fix_shop_damage, discard_damage_owned_by
#[test]
fn on_her_return_the_shop_is_mended_in_silence() {
    let (mut w, shk) = keeper_at_post();
    old_damage(&mut w, DOOR, door(DoorState::Broken));
    old_damage(&mut w, GAP, door(DoorState::NoDoor));
    w.add_damage(at(18, 4), 0); // too recent
    let mut events = Vec::new();
    w.fix_shop_damage(&mut events);
    assert!(events.is_empty(), "{events:?}");
    assert_eq!(*w.level.get_tile(DOOR), door(DoorState::Closed));
    assert!(matches!(w.level.get_tile(GAP), Tile::Wall { .. }));
    assert_eq!(w.level.damagelist.len(), 1);
    let elsewhere = at(40, 10);
    w.add_damage(elsewhere, 0);
    w.discard_damage_owned_by(shk);
    assert_eq!(w.level.damagelist.len(), 1);
    assert_eq!(w.level.damagelist[0].place, elsewhere);
}

/// The hero, lawful and with `gold`, broke the door for 400 zorkmids this turn; the lines
/// of the shopkeeper who asks (`rn2(50)` is not 0).
fn broke_the_door(w: &mut SimulationWorld, gold: u32) -> Vec<String> {
    w.arena.actors[w.player_id].alignment = Alignment::Lawful;
    w.player_gold = gold;
    w.add_damage(DOOR, 400); // SHOP_DOOR_COST
    let mut events = Vec::new();
    if gold >= 400 {
        tape(w, &[("rn2", 50, 1)]);
    }
    w.pay_for_damage("break", false, &mut events);
    assert_eq!(w.tape_left(), 0);
    said(&events)
}

fn answer(w: &mut SimulationWorld, reply: Reply) -> Vec<String> {
    said(&w.step_player_action(ActionAst::Answer(reply)))
}

// C: shk.c pay_for_damage
#[test]
fn the_hero_pays_for_the_door_with_her_credit_first() {
    let (mut w, shk) = keeper_at_post();
    eshk(&mut w, shk).credit = 100;
    assert!(broke_the_door(&mut w, 1000).is_empty());
    let asked = w.pending_question().unwrap();
    let want = "\"Minx!  You did 400 zorkmids worth of damage!\"  Pay?";
    assert_eq!(asked.text, want);
    tape(&mut w, &[("rnd", 2, 1)]); // splitobj's next_ident of the 300 gold pieces
    let lines = answer(&mut w, Reply::Yes);
    let mollified = "Mollified, Holmavik accepts your restitution.";
    assert_eq!(lines.last().unwrap(), mollified);
    assert_eq!((w.player_gold, eshk(&mut w, shk).credit), (700, 0));
    assert!(w.arena.actors[shk].is_peaceful && w.pending.is_none());
}

// C: shk.c pay_for_damage
#[test]
fn a_hero_who_will_not_pay_is_pursued() {
    let (mut w, shk) = keeper_at_post();
    broke_the_door(&mut w, 1000);
    let record = w.alignment_record;
    let lines = answer(&mut w, Reply::No);
    assert_eq!(lines, ["\"Oh, yes!  You'll pay!\""]);
    assert!(eshk(&mut w, shk).following && !w.arena.actors[shk].is_peaceful);
    assert_eq!((w.alignment_record, w.player_gold), (record - 1, 1000));
}

/// The trace shop-striking up to the zap that breaks the door, and what C records from
/// `pay_for_damage`'s first draw to the end of the turn.
fn before_the_zap() -> (SimulationWorld, Vec<TraceEvent>) {
    let t = oracle::load("shop-striking");
    let first = |e: &TraceEvent| matches!(e, TraceEvent::Rng(d) if d.site.contains("shk.c:5297"));
    let first = t.events.iter().position(first).expect("C's roll");
    let is_zap = |e: &TraceEvent| matches!(e, TraceEvent::Cmd(c) if c == "key z");
    let zap = t.events[..first].iter().rposition(is_zap).expect("the zap");
    let mut l = Loader::new(&t);
    t.events[..zap].iter().for_each(|e| {
        l.apply_event(e);
    });
    l.end_group();
    let turn = t.events[first..].iter();
    let turn = turn.take_while(|e| !matches!(e, TraceEvent::State { .. }));
    (l.world, turn.cloned().collect())
}

// C: shk.c pay_for_damage, against the trace shop-striking
#[test]
fn c_records_the_payment_for_a_door_and_the_keepers_way_home() {
    let (mut w, c) = before_the_zap();
    let shk = w.fmon().into_iter().find(|&m| w.arena.actors[m].mon.isshk);
    let shk = shk.expect("Asidonhopo");
    let (gold, his) = (w.player_gold, shk_money(&w, shk));
    let draws = c.iter().filter_map(|e| match e {
        TraceEvent::Rng(d) => Some(d.clone()),
        _ => None,
    });
    w.level.set_tile(DOOR, door(DoorState::Broken));
    w.vision_recalc();
    w.add_damage(DOOR, 400); // SHOP_DOOR_COST, shk.h
    w.attach_tape(draws.collect());
    let mut events = Vec::new();
    w.pay_for_damage("break", false, &mut events);
    assert!(events.is_empty());
    let asks = c.iter().find_map(|e| match e {
        TraceEvent::Ask(a) => Some(a.clone()),
        _ => None,
    });
    assert_eq!(w.pending_question().map(|q| q.text), asks);
    if let Some(PendingQuestion::PayDamage(q)) = &mut w.pending {
        q.spent = 12; // the zap's move, for the monsters' after her answer
    }
    let lines = answer(&mut w, Reply::Yes);
    let said = c.iter().filter_map(|e| match e {
        TraceEvent::Msg(m) => Some(m.clone()),
        _ => None,
    });
    assert_eq!(lines, said.collect::<Vec<_>>());
    assert_eq!(w.tape_left(), 0);
    // C's lines after the turn: `mon 54 x=21 y=4`, his gold 1430, hers 100
    assert_eq!(w.arena.actors[shk].coord, at(21, 4));
    assert_eq!((gold, w.player_gold), (500, 100));
    assert_eq!((his, shk_money(&w, shk)), (1030, 1430));
}

fn shk_money(w: &SimulationWorld, shk: ActorId) -> u32 {
    let gold = w.minvent(shk).into_iter().map(|o| &w.arena.items[o]);
    gold.filter(|i| i.name == "gold piece")
        .map(|i| i.quantity)
        .sum()
}

// C: shk.c pay_for_damage
#[test]
fn a_hero_who_cannot_pay_is_not_asked() {
    let (mut w, shk) = keeper_at_post();
    let lines = broke_the_door(&mut w, 0);
    assert_eq!(lines, ["\"How dare you break my door?\""]);
    assert!(w.pending.is_none() && eshk(&mut w, shk).following);
    // damage of an earlier turn, or for nothing, is no one's business
    let (mut w, shk) = keeper_at_post();
    w.add_damage(DOOR, 0);
    let mut events = Vec::new();
    w.pay_for_damage("break", false, &mut events);
    w.level.damagelist[0].cost = 400;
    w.level.damagelist[0].when -= 1;
    w.pay_for_damage("break", false, &mut events);
    assert!(events.is_empty() && !eshk(&mut w, shk).following);
}

// C: shk.c pay_for_damage
#[test]
fn a_keeper_three_squares_away_leaps_to_the_hero_and_back() {
    let (mut w, shk) = keeper_at_post();
    w.arena.actors[shk].coord = at(19, 3);
    w.player_gold = 1000;
    w.add_damage(DOOR, 400);
    let mut events = Vec::new();
    w.pay_for_damage("break", false, &mut events);
    assert_eq!(said(&events), ["Holmavik leaps towards you!"]);
    // where he comes to is `enexto`'s; any square but his post is left again
    w.arena.actors[shk].coord = at(23, 3);
    let lines = answer(&mut w, Reply::Yes);
    assert_eq!(lines[1..], ["Holmavik shifts location."]);
    assert_eq!(w.arena.actors[shk].coord, POST);
}

// C: shk.c pay_for_damage
#[test]
fn outside_the_shop_the_keeper_shows_up_at_the_door() {
    let (mut w, shk) = keeper_at_post();
    let hero = w.player_id;
    w.arena.actors[hero].coord = at(21, 7);
    w.hero_rooms.ushops = [0; 5];
    w.level.set_tile(DOOR, door(DoorState::Broken));
    let newt = create_monster_record(M::NEWT, DOOR, &mut w.rng.clone());
    let newt = w.arena.spawn_actor(newt);
    w.add_damage(DOOR, 400);
    let mut events = Vec::new();
    w.pay_for_damage("destroy", true, &mut events);
    let lines = said(&events);
    let voice = ["You hear an angry voice:", "\"Out of my way, scum!\""];
    assert_eq!(lines[..2], voice);
    assert_eq!(lines.last().unwrap(), "\"How dare you destroy my door?\"");
    assert_eq!(w.arena.actors[shk].coord, DOOR);
    assert_ne!(w.arena.actors[newt].coord, DOOR);
}

// C: zap.c bhit, shk.c pay_for_damage
#[test]
fn a_hero_whose_wand_breaks_the_door_is_asked_to_pay() {
    let (mut w, shk) = keeper_at_post();
    let hero = w.player_id;
    // at his post the bolt would strike him through the broken door
    w.arena.actors[shk].coord = at(23, 3);
    w.arena.actors[hero].coord = at(21, 7);
    w.hero_rooms.ushops = [0; 5];
    w.player_gold = 1000;
    w.level.set_tile(DOOR, door(DoorState::Closed));
    let rec = create_item_record(
        K::WAN_STRIKING,
        ItemLocation::CarriedBy(hero),
        Buc::Uncursed,
    );
    let wand = w.arena.spawn_item(rec);
    w.arena.items[wand].enchantment = 4;
    let carried = w.arena.items_carried_by(hero);
    w.step_player_action(ActionAst::ZapSelectedWand {
        item_index: carried.iter().position(|c| *c == wand).unwrap() as u32,
        expected_item: Some(wand),
        dir: Direction::North,
        energy: 6,
    });
    assert_eq!(*w.level.get_tile(DOOR), door(DoorState::Broken));
    let asked = w.pending_question().unwrap().text;
    assert!(asked.contains("You did 400 zorkmids worth of damage!"));
    assert_eq!(w.arena.actors[shk].coord, DOOR, "he shows up at the damage");
    // the monsters wait for her answer
    answer(&mut w, Reply::Yes);
    assert_eq!(w.player_gold, 600);
}

// C: shk.c shopdig
#[test]
fn the_keeper_warns_a_digger_and_takes_her_pack_before_she_falls() {
    let (mut w, shk) = keeper_at_post();
    let mut events = Vec::new();
    w.shopdig(false, &mut events);
    let want = ["\"Madam, do not damage the floor here!\""];
    assert_eq!(said(&events), want);

    let hero = w.player_id;
    let [axe, ring, arrows, cloak] = [K::AXE, K::RIN_ADORNMENT, K::ARROW, K::ROBE].map(|kind| {
        let rec = create_item_record(kind, ItemLocation::CarriedBy(hero), Buc::Uncursed);
        w.arena.spawn_item(rec)
    });
    w.set_uwep(Some(axe));
    w.setworn(Some(cloak), WornMask::W_ARMC);
    w.setworn(Some(arrows), WornMask::W_QUIVER);
    w.player_gold = 55;
    let mut events = Vec::new();
    w.shopdig(true, &mut events);
    assert_eq!(said(&events), ["Holmavik grabs your backpack!"]);
    let left = w.arena.items_carried_by(hero);
    // in the order of their slots, which the level's own objects may have freed
    assert_eq!(left.len(), 2, "{left:?}");
    let stays = left.contains(&axe) && left.contains(&cloak);
    assert!(stays, "what she wears and wields stays: {left:?}");
    assert_eq!(w.arena.items[ring].location, ItemLocation::CarriedBy(shk));
    assert_eq!(w.player_gold, 0);
    eshk(&mut w, shk).bill.clear();
    // owing nothing, she falls with her pack
    let mut events = Vec::new();
    w.shopdig(true, &mut events);
    assert!(events.is_empty());
}

// C: shk.c shopdig
#[test]
fn a_knight_in_a_pit_is_warned_and_feels_like_a_thief() {
    let (mut w, shk) = keeper_at_post();
    w.role_id = Some(RoleId::Knight);
    w.arena.actors[w.player_id].alignment = Alignment::Lawful;
    w.plight.utraptype = UTrapType::Pit;
    let record = w.alignment_record;
    let careful = "\"Be careful, madam, or you might fall through the floor.\"";
    let thief = "You feel like a common thief.";
    let mut events = Vec::new();
    w.shopdig(false, &mut events);
    assert_eq!(said(&events), [careful, thief]);
    // with the keeper out of his shop only her conscience speaks
    w.arena.actors[shk].coord = at(40, 10);
    let mut events = Vec::new();
    w.shopdig(true, &mut events);
    assert_eq!(said(&events), [thief]);
    assert_eq!(w.alignment_record, record - 2);
}

// C: dig.c watch_dig
#[test]
fn the_watch_stops_a_digger_and_arrests_one_with_a_wand() {
    let (mut w, _) = keeper_at_post();
    w.level.flags.has_town = true;
    let c = empty_spot(&w);
    let watchman = create_monster_record(M::WATCHMAN, c, &mut w.rng.clone());
    let watchman = w.arena.spawn_actor(watchman);
    w.arena.actors[watchman].is_peaceful = true;
    w.level.set_tile(DOOR, door(DoorState::Closed));
    let mut said_at = |c, zap| {
        let mut events = Vec::new();
        w.carry.digging.warned = false; // as use_pick_axe2 at a new square
        w.watch_dig(None, c, zap, &mut events);
        assert_eq!(w.carry.digging.warned, c != POST && !zap);
        (said(&events), w.arena.actors[watchman].is_peaceful)
    };
    let hey = |what| vec![format!("\"Hey, stop damaging that {what}!\"")];
    assert_eq!(said_at(GAP, false), (hey("wall"), true));
    assert_eq!(said_at(DOOR, false), (hey("door"), true));
    assert_eq!(said_at(POST, true), (Vec::new(), true), "a floor");
    let (lines, peaceful) = said_at(GAP, true);
    assert_eq!(lines[0], "\"Halt, vandal!  You're under arrest!\"");
    assert!(!peaceful);
    // the second warning is an arrest too
    w.arena.actors[watchman].is_peaceful = true;
    w.carry.digging.warned = true;
    let mut events = Vec::new();
    w.watch_dig(Some(watchman), DOOR, false, &mut events);
    assert_eq!(said(&events)[0], "\"Halt, vandal!  You're under arrest!\"");
    assert!(!w.arena.actors[watchman].is_peaceful);
}

// C: dokick.c drop_to, impact_drop
#[test]
fn an_impact_on_the_stairs_drops_the_goods_and_the_hero_owes_for_them() {
    let (mut w, shk) = keeper_at_post();
    let c = empty_spot(&w);
    w.hero_rooms.urooms = [eshk(&mut w, shk).shoproom as u8, 0, 0, 0, 0];
    let depth = w.depth;
    let below = (BranchId::DungeonsOfDoom, depth + 1);
    assert_eq!(w.drop_to(3, c), Some(below)); // MIGR_STAIRS_UP
    assert_eq!(w.drop_to(-1, c), None); // MIGR_NOWHERE
    let goods = [K::DAGGER, K::DAGGER].map(|kind| put(&mut w, kind, c));
    let mut events = Vec::new();
    w.impact_drop(None, c, 0, &mut events);
    assert!(events.is_empty(), "nothing leads down from here");
    support_made::stairs_at(&mut w, c, false);
    // the top one falls, the other stays
    tape(&mut w, &[("rn2", 3, 0), ("rn2", 3, 1)]);
    let debit = eshk(&mut w, shk).debit;
    w.impact_drop(None, c, 0, &mut events);
    assert_eq!(w.tape_left(), 0);
    assert_eq!(w.arena.items_at_floor(c), [goods[0]]);
    let owed = eshk(&mut w, shk).debit - debit;
    assert!(owed > 0);
    assert_eq!(
        said(&events),
        [
            "One of the adjacent objects falls down the stairs.".to_string(),
            format!("You owe Holmavik {owed} zorkmids for goods lost.")
        ]
    );
}

// C: dokick.c impact_drop
#[test]
fn goods_that_fall_while_she_is_out_of_the_shop_are_stolen() {
    let (mut w, shk) = keeper_at_post();
    let c = empty_spot(&w);
    support_made::stairs_at(&mut w, c, false);
    let rock = put(&mut w, K::ROCK, c);
    put(&mut w, K::DAGGER, c);
    let boulder = put(&mut w, K::BOULDER, c);
    let hero = w.player_id;
    w.arena.actors[hero].coord = at(21, 8);
    // a rock does not move the boulder: one draw, for the dagger
    tape(&mut w, &[("rn2", 3, 0)]);
    let mut events = Vec::new();
    w.impact_drop(Some(rock), c, 0, &mut events);
    assert_eq!(w.tape_left(), 0);
    assert_eq!(w.arena.items_at_floor(c), [boulder, rock]);
    let robbed = eshk(&mut w, shk).robbed;
    let lines = said(&events);
    assert!(lines.contains(&format!("You removed {robbed} zorkmids worth of goods!")));
    assert!(eshk(&mut w, shk).following);
}
