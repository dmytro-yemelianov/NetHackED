//! Card V1, the vault's guard (C vault.c), against the `vault-*` traces of
//! O1. Their replay stops at the first command on `dosounds` (C1), so, as
//! for T1, each test takes the world of the trace before a command, calls
//! the port with the draws C made in it, and compares its lines and the
//! guard's record (`egd`) with C's.

#[path = "support/gear.rs"]
mod gear;
#[allow(dead_code)] // gear's pack_hero reaches them
#[path = "support/one_hero.rs"]
mod one_hero;
#[allow(dead_code)]
#[path = "support/pack_hero.rs"]
mod pack_hero;

use nethacked_arena::ActorId;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_dungeon::room::rtype::VAULT;
use nethacked_sim::oracle::{mon_fields, Draw, Loader, StateLine, TraceEvent};
use nethacked_sim::{Buc, SimulationWorld, Tile};
use nethacked_types::Coord;
use serde_json::Value;

use crate::temple_tests::{answer, asks, before, before_cmd, draws_at, hero_to, msgs, said};

/// The guard: the trace's monster 65.
fn guard(w: &SimulationWorld) -> ActorId {
    let mut all = w.arena.actors.iter();
    all.find_map(|(id, a)| (a.mon.m_id == 65).then_some(id))
        .expect("the guard")
}

/// C's draws in `events` but those of the turn around the call.
fn draws_but_turn(events: &[TraceEvent]) -> Vec<Draw> {
    let turn = ["maybe_generate_rnd_mon", "dosounds", "moveloop_core"];
    let draws = events.iter().filter_map(|e| match e {
        TraceEvent::Rng(d) => Some(d),
        _ => None,
    });
    let of_turn = |d: &&Draw| d.site.split(' ').next().is_some_and(|f| turn.contains(&f));
    draws.filter(|d| !of_turn(d)).cloned().collect()
}

/// The commands of `events`, each with what follows it.
fn groups(events: &[TraceEvent]) -> Vec<Vec<TraceEvent>> {
    let mut out: Vec<Vec<TraceEvent>> = Vec::new();
    for e in events {
        match (e, out.last_mut()) {
            (TraceEvent::Cmd(_), _) | (_, None) => out.push(vec![e.clone()]),
            (_, Some(g)) => g.push(e.clone()),
        }
    }
    out
}

/// C's line of the guard in `events`, if it wrote one.
fn c_guard(events: &[TraceEvent]) -> Option<StateLine> {
    let lines = events.iter().filter_map(|e| match e {
        TraceEvent::State { tag, text } if tag == "mon" => StateLine::parse(tag, text).ok(),
        _ => None,
    });
    lines
        .into_iter()
        .find(|l| l.words.first().map(String::as_str) == Some("65"))
}

/// C's `egd` after `events` (the engine's `before` when C wrote none), and
/// the engine's now.
fn egds(w: &SimulationWorld, events: &[TraceEvent], before: &Value) -> (Value, Value) {
    let c = c_guard(events).and_then(|l| l.fields.get("egd").cloned());
    let grd = guard(w);
    (
        c.unwrap_or_else(|| before.clone()),
        mon_fields(w, grd)["egd"].clone(),
    )
}

/// C vault.c:917 (F199): when the guard vanishes on his own move, C's
/// `postmov` draws <0,0> and prints its own error; not the guard's lines.
fn c_disorder(line: &str) -> bool {
    line.starts_with("newsym: attempting")
        || line.starts_with("Program in disorder!")
        || line.starts_with("Please report these messages")
}

/// C vault.c:317-629 `invault`: on the 30th turn in the vault its guard
/// breaks in by the wall toward the nearest corridor and asks who the hero
/// is. "Fred", with gold, is told to drop it and follow; his door is the
/// first square of his corridor (vault-fred, vault-stay). "Croesus", alive,
/// sends him off (vault-croesus).
// C: vault.c invault
#[test]
fn a_guard_comes_on_the_thirtieth_turn_and_asks_who_the_hero_is() {
    for name in ["vault-fred", "vault-stay", "vault-croesus"] {
        let (l, cmd) = before(name, "Hello stranger", 2);
        let mut w = l.world;
        w.move_update(false);
        w.attach_tape(draws_but_turn(&cmd));
        let mut events = Vec::new();
        let ask = w.invault_asks(&mut events).expect("the guard asks");
        let c = msgs(&cmd);
        assert_eq!(said(&events), c[..1], "{name}");
        assert_eq!(asks(&cmd)[0], ask.prompt, "{name}");
        let mut events = Vec::new();
        w.guard_answer(&ask, &answer(&cmd), &mut events);
        assert_eq!(said(&events), c[1..], "{name}");
        assert_eq!(w.tape_left(), 0, "{name}");
        assert_eq!(w.hero_rooms.uinvault, 31, "{name}");
        let grd = ask.guard;
        if name == "vault-croesus" {
            assert_eq!(w.arena.actors[grd].hp, 0, "{name}: he is gone");
            continue;
        }
        let (c_egd, egd) = egds(&w, &cmd, &Value::Null);
        assert_eq!(egd, c_egd, "{name}");
        let door = Coord::new(21, 3).unwrap();
        assert!(
            matches!(w.level.get_tile(door), Tile::Door { .. }),
            "{name}"
        );
    }
}

/// C vault.c:888-1201 `gd_move` and vault.c:836-866 `gd_move_cleanup`: the
/// guard digs his corridor a square a turn toward his goal, the hero
/// behind him; at its end he vanishes, and once she is out of it the
/// corridor goes and its squares are stone again, the door a wall.
// C: vault.c gd_move
#[test]
fn the_guard_leads_the_hero_out_by_his_corridor_and_it_goes() {
    let (mut l, events) = before("vault-fred", "You see here 118", 11);
    let grd = guard(&l.world);
    for (i, g) in groups(&events).iter().enumerate() {
        walk(&mut l, grd, g, i);
    }
    let w = &l.world;
    assert!(!w.arena.actors[grd].mon.isgd, "the guard is done");
    assert_eq!(*w.level.get_tile(Coord::new(21, 3).unwrap()), Tile::VWALL);
    for x in 22..=29 {
        assert_eq!(
            *w.level.get_tile(Coord::new(x, 3).unwrap()),
            Tile::Stone,
            "{x}"
        );
    }
}

/// One turn of the walk: the hero's step (C's hero line), then the guard's
/// move if C made one, compared with C's.
fn walk(l: &mut Loader, grd: ActorId, g: &[TraceEvent], i: usize) {
    if g.iter()
        .any(|e| matches!(e, TraceEvent::State { tag, .. } if tag == "hero"))
    {
        hero_to(l, g);
    }
    let w = &mut l.world;
    w.move_update(false);
    if !w.arena.actors[grd].mon.isgd {
        return; // gone
    }
    // C mon.c movemon_singlemon: a guard parked at <0,0> still moves
    let parked = w.arena.actors[grd].coord.x == 0;
    if draws_at(g, &["distfleeck"]).is_empty() && !parked {
        return; // the guard did not move
    }
    let before = mon_fields(w, grd)["egd"].clone();
    w.attach_tape(draws_at(g, &["gd_move", "collect_coords", "obj_resists"]));
    let mut ev = Vec::new();
    let _ = w.gd_move(grd, &mut ev);
    let c = msgs(g)
        .into_iter()
        .filter(|m| !c_disorder(m) && !m.starts_with("You see here"));
    assert_eq!(said(&ev), c.collect::<Vec<_>>(), "turn {i}");
    assert_eq!(w.tape_left(), 0, "turn {i}");
    if !w.arena.actors[grd].mon.isgd {
        return; // gone: C's line is of a monster freed
    }
    let (c_egd, egd) = egds(w, g, &before);
    assert_eq!(egd, c_egd, "turn {i}");
    if let Some(x) = c_guard(g).and_then(|l| l.fields.get("x").and_then(Value::as_u64)) {
        assert_eq!(w.arena.actors[grd].coord.x as u64, x, "turn {i}");
    }
}

/// C vault.c:944-984 `gd_move` at the guard's door: a hero who stays in
/// the vault with her gold is told again to drop it, and at the seventh
/// warning the guard walls up his door and attacks (vault-stay).
// C: vault.c gd_move
#[test]
fn the_guard_warns_a_hero_who_stays_then_attacks() {
    // the commands after the hero's answer
    let (mut l, events) = before_cmd("vault-stay", 31, 8);
    let grd = guard(&l.world);
    for (i, g) in groups(&events).iter().enumerate() {
        let w = &mut l.world;
        w.move_update(false);
        if draws_at(g, &["distfleeck"]).is_empty() {
            continue; // the guard did not move
        }
        let before = mon_fields(w, grd)["egd"].clone();
        w.attach_tape(draws_at(g, &["collect_coords"]));
        let mut ev = Vec::new();
        let r = w.gd_move(grd, &mut ev);
        let c = msgs(g).into_iter().filter(|m| m.starts_with('"'));
        assert_eq!(said(&ev), c.collect::<Vec<_>>(), "turn {i}");
        assert_eq!(w.tape_left(), 0, "turn {i}");
        let (c_egd, egd) = egds(w, g, &before);
        assert_eq!(egd, c_egd, "turn {i}");
        if r == -1 {
            let rec = &w.arena.actors[grd];
            assert!(!rec.is_peaceful);
            assert_eq!(rec.coord, Coord::new(20, 4).unwrap(), "C's mnexto");
            let door = w.level.get_tile(Coord::new(21, 3).unwrap());
            assert_eq!(*door, Tile::VWALL);
            return;
        }
    }
    panic!("the guard never attacked");
}

fn reload(w: &SimulationWorld) -> SimulationWorld {
    let json = w.to_save_json().unwrap();
    SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap()
}

/// A save and a load keep the guard in the middle of his corridor, his
/// record and the squares he dug; he walks on from it as C's guard does.
// C: vault.c gd_move
#[test]
fn a_guard_in_his_corridor_survives_save() {
    let (mut l, events) = before("vault-fred", "You see here 118", 5);
    let grd = guard(&l.world);
    let groups = groups(&events);
    for (i, g) in groups.iter().take(4).enumerate() {
        walk(&mut l, grd, g, i);
    }
    let w = &l.world;
    let back = reload(w);
    assert_eq!(mon_fields(&back, grd), mon_fields(w, grd));
    assert_eq!(back.arena.actors[grd].mon.egd, w.arena.actors[grd].mon.egd);
    for x in 22..=25 {
        let c = Coord::new(x, 3).unwrap();
        assert_eq!(back.level.get_tile(c), w.level.get_tile(c), "{x}");
    }
    l.world = back;
    walk(&mut l, grd, &groups[4], 4);
}

/// C vault.c:1205-1247 `paygd`: a hero who dies in the vault with gold and
/// its guard about leaves it to the Magic Memory Vault at her feet; the
/// guard goes.
// C: vault.c paygd
#[test]
fn a_hero_who_dies_in_the_vault_leaves_her_gold_to_it() {
    let (l, cmd) = before("vault-fred", "Hello stranger", 2);
    let mut w = l.world;
    w.move_update(false);
    w.attach_tape(draws_but_turn(&cmd));
    let mut events = Vec::new();
    let ask = w.invault_asks(&mut events).expect("the guard asks");
    w.guard_answer(&ask, &answer(&cmd), &mut events);
    let here = w.hero_coord();
    let floor = |w: &SimulationWorld| -> i64 {
        let pile = w.arena.items_at_floor(here).into_iter();
        let gold = pile.filter(|&id| w.otyp(id) == Some(nethacked_data::ItemKindId::GOLD_PIECE));
        gold.map(|id| i64::from(w.arena.items[id].quantity)).sum()
    };
    let was = floor(&w);
    let mut events = Vec::new();
    w.paygd(false, &mut events);
    assert_eq!(
        said(&events),
        ["Your 5 zorkmids goes into the Magic Memory Vault."]
    );
    assert_eq!(floor(&w), was + 5);
    assert_eq!(w.arena.actors[ask.guard].hp, 0, "the guard goes");
}

/// C vault.c:175-189 `grddead` through mon.c:3273 `mongone`: a guard who
/// goes while his corridor stands takes it with him, and the hero who
/// sees a square of it go is told, as C's `clear_fcorr` says: the turn of
/// vault-fred where she leaves his corridor, with the draws of its
/// `mongone`.
// C: vault.c grddead
#[test]
fn a_guard_who_goes_takes_his_corridor_and_says_so() {
    let (mut l, events) = before("vault-fred", "You see here 118", 11);
    let grd = guard(&l.world);
    let groups = groups(&events);
    for (i, g) in groups.iter().take(10).enumerate() {
        walk(&mut l, grd, g, i);
    }
    let g = &groups[10];
    hero_to(&mut l, g);
    let w = &mut l.world;
    w.move_update(false);
    assert!(
        w.arena.actors[grd].mon.isgd,
        "parked, his corridor standing"
    );
    w.attach_tape(draws_at(g, &["obj_resists"]));
    let mut ev = Vec::new();
    let (dug, over) = (Coord::new(25, 3).unwrap(), Coord::new(25, 2).unwrap());
    w.level.set_seenv(dug, 0xff);
    w.level.set_seenv(over, 0xff);
    w.mongone(grd, &mut ev);
    assert_eq!(said(&ev), ["The corridor disappears."]);
    assert_eq!(w.level.seenv(dug), 0, "blackout: seen from itself");
    let below = 0x10 | 0x20 | 0x40; // SV4, SV5, SV6: seen from the three squares under it
    assert_eq!(w.level.seenv(over), !below);
    assert_eq!(w.tape_left(), 0);
    assert!(!w.arena.actors[grd].mon.isgd, "for dmonsfree");
    let door = Coord::new(21, 3).unwrap();
    assert_eq!(*w.level.get_tile(door), Tile::VWALL);
    assert_eq!(w.level.wall_info(door), 2, "C's fakecorr[0].flags");
    for x in 22..=29 {
        assert_eq!(
            *w.level.get_tile(Coord::new(x, 3).unwrap()),
            Tile::Stone,
            "{x}"
        );
    }
}

/// C mon.c:3106-3110 `mondead`: a dead guard's corridor is taken away
/// after life-saving and before `m_detach`. An amulet that saves him
/// leaves him a guard with his corridor; without one, `grddead` parks
/// him at <0,0> to clear the square he stood on, and the corridor goes.
// C: mon.c mondead
#[test]
fn a_dead_guard_takes_his_corridor_after_life_saving() {
    for saved in [true, false] {
        let (mut l, events) = before("vault-fred", "You see here 118", 1);
        let grd = guard(&l.world);
        walk(&mut l, grd, &groups(&events)[0], 0);
        let w = &mut l.world;
        let (door, corr) = (Coord::new(21, 3).unwrap(), Coord::new(22, 3).unwrap());
        assert_eq!(w.arena.actors[grd].coord, corr, "the guard on his corridor");
        if saved {
            let amulet = K::AMULET_OF_LIFE_SAVING;
            gear::give_worn(w, grd, amulet, Buc::Uncursed, 0, WornMask::W_AMUL);
        }
        let egd = w.arena.actors[grd].mon.egd.clone();
        let tiles = (
            w.level.get_tile(door).clone(),
            w.level.get_tile(corr).clone(),
        );
        w.mondead(grd, &mut Vec::new());
        let rec = &w.arena.actors[grd];
        if saved {
            assert!(rec.hp > 0 && rec.mon.isgd, "still a guard");
            assert_eq!(rec.coord, corr);
            assert_eq!(rec.mon.egd, egd, "his record");
            assert_eq!(
                (w.level.get_tile(door), w.level.get_tile(corr)),
                (&tiles.0, &tiles.1)
            );
        } else {
            assert!(rec.hp == 0 && !rec.mon.isgd, "disposed of");
            assert_eq!(rec.coord.x, 0, "parked by grddead");
            assert_eq!(*w.level.get_tile(door), Tile::VWALL);
            assert_eq!(*w.level.get_tile(corr), Tile::Stone);
        }
    }
}

/// C teleport.c:454, :553-565 `teleds`: the guard of the vault she is in
/// is found before she moves; if she lands out of the vault, with gold
/// and not next to him, `uleftvault` sets him loose (vault.c:263-271);
/// `u.urooms` is the vault's again for `spoteffects`. Landing in the
/// vault leaves him peaceful (vault-stay, after her answer).
// C: teleport.c teleds
#[test]
fn a_hero_who_teleports_out_of_the_vault_sets_its_guard_loose() {
    for out in [true, false] {
        let (l, _) = before_cmd("vault-stay", 31, 1);
        let mut w = l.world;
        w.move_update(false);
        let grd = guard(&w);
        let gat = w.arena.actors[grd].coord;
        let urooms = w.hero_rooms.urooms;
        assert!(w.vault_occupied(&urooms[..1]) != 0 && w.player_gold > 0);
        let far = |c: Coord| c.x.abs_diff(gat.x) > 1 || c.y.abs_diff(gat.y) > 1;
        let outside = |w: &SimulationWorld, c: Coord| {
            *w.level.get_tile(c) == Tile::Room && w.in_rooms(c, VAULT).is_empty() && far(c)
        };
        let to = if out {
            let all = (1..80).flat_map(|x| (1..20).map(move |y| Coord::new(x, y).unwrap()));
            all.into_iter().find(|&c| outside(&w, c)).expect("a room")
        } else {
            Coord::new(20, 4).unwrap()
        };
        w.teleds(to, &mut Vec::new());
        assert_eq!(w.hero_coord(), to);
        assert_eq!(w.arena.actors[grd].is_peaceful, !out, "out: {out}");
        // put back for spoteffects, which enters her new rooms
        assert_eq!(w.hero_rooms.urooms0, urooms);
        let rooms = w.in_rooms(to, 0);
        assert_eq!(w.hero_rooms.urooms[..rooms.len()], rooms);
    }
}

/// Every square but the hero's and the guard's is stone.
fn no_room(w: &mut SimulationWorld, grd: ActorId) {
    let stays = [w.hero_coord(), w.arena.actors[grd].coord];
    for x in 1..nethacked_types::COLNO {
        for y in 0..nethacked_types::ROWNO {
            let c = Coord::new_unchecked(x, y);
            if !stays.contains(&c) {
                w.level.set_tile(c, Tile::Stone);
            }
        }
    }
}

/// GR24-13: the guard who attacks at his seventh warning finds no square beside her on a full
/// level and goes to limbo (mon.c mnexto), angry, in his own turn.
// C: vault.c gd_move, monmove.c m_move
#[test]
fn a_guard_who_attacks_with_no_room_beside_her_goes_to_limbo() {
    let (mut l, _) = before_cmd("vault-stay", 31, 8);
    let w = &mut l.world;
    w.move_update(false);
    let grd = guard(w);
    let egrd = w.arena.actors[grd].mon.egd.as_mut().unwrap();
    egrd.warncnt = 7;
    no_room(w, grd);
    w.dochugw(grd, true, &mut Vec::new());
    assert!(!w.fmon().contains(&grd));
    assert_eq!(w.migrating.len(), 1);
    w.step_player_action(nethacked_sim::ActionAst::Wait);
    assert!(!w.migrating[0].actor.is_peaceful);
}

/// GR24-13: she dies outside the vault with an angry guard about, and he finds no square beside
/// her: her gold goes to the vault all the same, and he goes.
// C: vault.c paygd
#[test]
fn a_guard_in_limbo_still_remits_her_gold() {
    let (l, _) = before_cmd("vault-stay", 31, 8);
    let mut w = l.world;
    w.move_update(false);
    let grd = guard(&w);
    w.arena.actors[grd].is_peaceful = false;
    w.hero_rooms.uinvault = 0;
    no_room(&mut w, grd);
    let gold = w.player_gold;
    assert!(gold > 0);
    let mut events = Vec::new();
    w.paygd(false, &mut events);
    assert_eq!(said(&events)[0], "It remits your gold to the vault.");
    let coin = Some(nethacked_data::ItemKindId::GOLD_PIECE);
    let lies = w.arena.items.iter().filter(|&(id, i)| {
        w.otyp(id) == coin && matches!(i.location, nethacked_arena::ItemLocation::Floor(_))
    });
    let lies: i64 = lies.map(|(_, i)| i64::from(i.quantity)).sum();
    assert!(lies >= i64::from(gold));
    w.step_player_action(nethacked_sim::ActionAst::Wait);
    assert!(w.migrating.is_empty() && !w.fmon().contains(&grd));
}

/// GR25-1: `findgd` takes the guard back from limbo and parks him at <0,0>: he is on `fmon` and
/// stays there, so his corridor goes with him and no second guard comes.
// C: vault.c findgd, steed.c place_monster (mon->mstate = MON_FLOOR)
#[test]
fn a_guard_taken_back_from_limbo_is_parked_on_the_level() {
    let (l, _) = before_cmd("vault-stay", 31, 8);
    let mut w = l.world;
    w.move_update(false);
    let grd = guard(&w);
    w.arena.actors[grd].is_peaceful = false;
    no_room(&mut w, grd);
    w.m_into_limbo(grd, &mut Vec::new());
    w.dmonsfree();
    assert_eq!((w.migrating.len(), w.fmon().contains(&grd)), (1, false));
    let grd = w.findgd().expect("the guard on his way back");
    w.dmonsfree();
    assert!(w.migrating.is_empty() && w.fmon().contains(&grd));
    let g = &w.arena.actors[grd];
    assert_eq!((g.coord.x, g.coord.y, g.mon.mstate), (0, 0, 0));
    assert_eq!(w.findgd(), Some(grd));
}
