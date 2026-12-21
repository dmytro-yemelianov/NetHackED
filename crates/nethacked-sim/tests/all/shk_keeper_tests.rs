//! Card S1: the hero enters and leaves a shop, and robs it (C hack.c
//! `check_special_room`, shk.c `u_entered_shop`, `u_left_shop`, `rob_shop`,
//! `call_kops`, `makekops`). The scenes are the general store of the traces
//! shop-pay-leave and shop-teleport (Holmavik's, x 19-23, y 3-5, its door at
//! (21,6)), as the loader reads them; the hero then steps by the engine. Her
//! debt is `debit`, as C's usage fees are, so no bill is added up (B1).

use nethacked_sim::oracle::{self, Loader, TraceEvent};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Coord, Direction};

const DOOR: Coord = Coord::new_unchecked(21, 6);

/// The world once `pred` holds after a state line of the trace `name`.
fn world_where(name: &str, pred: impl Fn(&SimulationWorld) -> bool) -> SimulationWorld {
    let t = oracle::load(name);
    let mut l = Loader::new(&t);
    for e in &t.events {
        l.apply_event(e);
        if matches!(e, TraceEvent::State { .. }) && pred(&l.world) {
            l.end_group();
            return l.world;
        }
    }
    panic!("{name}: the condition never holds");
}

fn said(events: &[GameEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// The lines of the trace `name` that `lines` holds, in their order there.
fn c_lines(name: &str, lines: &[String]) -> Vec<String> {
    let c = oracle::messages(&oracle::load(name));
    c.into_iter().filter(|m| lines.contains(m)).collect()
}

fn keeper(w: &SimulationWorld) -> nethacked_arena::ActorId {
    w.fmon()
        .into_iter()
        .find(|&m| w.arena.actors[m].mon.isshk)
        .expect("the general store has its keeper")
}

/// The hero in the shop, a step inside its door, owing `debit`.
fn inside_owing(debit: i64) -> SimulationWorld {
    let inside = Coord::new_unchecked(21, 5);
    let mut w = world_where("shop-pay-leave", |w| w.hero_coord() == inside);
    let shk = keeper(&w);
    w.arena.actors[shk].mon.eshk.as_deref_mut().unwrap().debit = debit;
    w
}

/// C hack.c:3659 and shk.c:884: stepping onto the shop's door enters it, and
/// its keeper greets the hero (shk.c:820, "Welcome to").
// C: shk.c u_entered_shop
#[test]
fn stepping_onto_the_door_enters_the_shop_and_its_keeper_greets() {
    let outside = Coord::new_unchecked(21, 7);
    let mut w = world_where("shop-pay-leave", |w| w.hero_coord() == outside);
    let events = w.step_player_action(ActionAst::Move(Direction::North));
    assert_eq!(w.hero_coord(), DOOR);
    let lines = said(&events);
    let c = c_lines("shop-pay-leave", &lines);
    assert_eq!(c.len(), 1, "{lines:?}");
    assert!(
        c[0].contains("Welcome to Holmavik's general store!"),
        "{c:?}"
    );
    assert_eq!(w.hero_rooms.ushops_entered, [3, 0, 0, 0, 0]);
    let shk = keeper(&w);
    let e = w.arena.actors[shk].mon.eshk.as_deref().unwrap();
    assert_eq!(e.visitct, 1);
}

/// C shk.c:603-612: on the door with a debt the keeper reminds the hero,
/// "Please pay before leaving."; she is not out yet.
// C: shk.c u_left_shop
#[test]
fn on_the_door_with_a_debt_the_keeper_asks_the_hero_to_pay() {
    let mut w = inside_owing(24);
    let events = w.step_player_action(ActionAst::Move(Direction::South));
    assert_eq!(w.hero_coord(), DOOR);
    let lines = said(&events);
    let c = c_lines("shop-pay-leave", &lines);
    assert_eq!(c, ["\"wizard!  Please pay before leaving.\""], "{lines:?}");
    let shk = keeper(&w);
    assert!(w.arena.actors[shk].is_peaceful);
}

/// C shk.c:576-579 and 510-556: out of the door with the debt, the hero robs
/// the shop: the keeper is after her and the Kops swarm around her, who
/// merely stepped out (`nearshop`).
// C: shk.c rob_shop
#[test]
fn out_of_the_door_with_a_debt_the_hero_robs_the_shop() {
    let mut w = inside_owing(24);
    w.step_player_action(ActionAst::Move(Direction::South));
    let events = w.step_player_action(ActionAst::Move(Direction::South));
    let lines = said(&events);
    let c = c_lines("shop-teleport", &lines);
    let want = [
        "You escaped the shop without paying!",
        "You stole 24 zorkmids worth of merchandise.",
        "An alarm sounds!",
    ];
    assert_eq!(c, want, "{lines:?}");
    let kops = lines.iter().position(|l| l == "The Keystone Kops appear!");
    assert!(kops.is_some_and(|k| k > 0), "{lines:?}");
    let shk = keeper(&w);
    let rec = &w.arena.actors[shk];
    let e = rec.mon.eshk.as_deref().unwrap();
    assert!(!rec.is_peaceful && e.following && e.robbed == 24);
    assert!(kops_near(&w, w.hero_coord()) >= 2, "rnd(5) + depth Kops");
}

/// C shk.c:658-676 and 549-563: an unpaid debt taken from afar is a robbery
/// too; the Kops come at the stairs and at the keeper.
// C: shk.c remote_burglary
#[test]
fn a_burglary_from_afar_sends_the_kops_after_the_hero() {
    let mut w = inside_owing(24);
    let mut events = Vec::new();
    w.remote_burglary(Coord::new_unchecked(22, 4), &mut events);
    let lines = said(&events);
    let c = c_lines("shop-teleport", &lines);
    assert!(
        c.contains(&"The Keystone Kops are after you!".to_string()),
        "{lines:?}"
    );
    let shk = keeper(&w);
    assert!(kops_near(&w, w.arena.actors[shk].coord) > 0);
}

/// The Kops (Keystone Kop, Kop Sergeant, ...) within two squares of `c`.
fn kops_near(w: &SimulationWorld, c: Coord) -> usize {
    w.fmon()
        .into_iter()
        .filter(|&m| {
            let a = &w.arena.actors[m];
            let near = a.coord.x.abs_diff(c.x) <= 2 && a.coord.y.abs_diff(c.y) <= 2;
            near && a.name.contains("Kop")
        })
        .count()
}
