//! Card S1: the hero enters and leaves a shop, and robs it (C hack.c
//! `check_special_room`, shk.c `u_entered_shop`, `u_left_shop`, `rob_shop`,
//! `call_kops`, `makekops`). The scenes are the general store of the traces
//! shop-pay-leave and shop-teleport (Holmavik's, x 19-23, y 3-5, its door at
//! (21,6)), as the loader reads them; the hero then steps by the engine. Her
//! debt is `debit`, as C's usage fees are, so no bill is added up (B1). The keeper's
//! move, his door and his quotes (`shk_move`, `block_door`, `price_quote`,
//! `shop_object`) are called directly, as no trace reaches them yet.

use nethacked_arena::{ActorId, Eshk};
use nethacked_data::ItemKindId as K;
use nethacked_sim::oracle::{self, Loader, TraceEvent};
use nethacked_sim::{ActionAst, DoorState, GameEvent, SimulationWorld, Tile};
use nethacked_types::{Coord, Direction};

pub(crate) const DOOR: Coord = Coord::new_unchecked(21, 6);
/// The keeper's post, `ESHK(shkp)->shk`, inside the door.
pub(crate) const POST: Coord = Coord::new_unchecked(21, 5);

/// The world once `pred` holds after a state line of the trace `name`.
pub(crate) fn world_where(name: &str, pred: impl Fn(&SimulationWorld) -> bool) -> SimulationWorld {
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

pub(crate) fn said(events: &[GameEvent]) -> Vec<String> {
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

pub(crate) fn keeper(w: &SimulationWorld) -> ActorId {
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
    eshk(&mut w, shk).debit = debit;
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
    assert!(e.bill.is_empty() && e.debit == 0, "setpaid");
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

/// The hero in the shop at (22,4), its keeper at his post beside her.
pub(crate) fn keeper_at_post() -> (SimulationWorld, ActorId) {
    let hero = Coord::new_unchecked(22, 4);
    let w = world_where("shop-pay-leave", |w| {
        w.hero_coord() == hero && w.actor_at(POST).is_some()
    });
    let shk = keeper(&w);
    (w, shk)
}

pub(crate) fn eshk(w: &mut SimulationWorld, shk: ActorId) -> &mut Eshk {
    w.arena.actors[shk].mon.eshk.as_deref_mut().unwrap()
}

/// A square of the shop's floor, off the post, with no object and no one on it.
pub(crate) fn empty_spot(w: &SimulationWorld) -> Coord {
    (3..=5)
        .flat_map(|y| (19..=23).map(move |x| Coord::new_unchecked(x, y)))
        .find(|&c| c != POST && w.arena.items_at_floor(c).is_empty() && w.actor_at(c).is_none())
        .expect("the store has an empty square")
}

/// C shk.c:5796: `block_door` asks `IS_SHOP(roomno)` with the shop's number as
/// `in_rooms` gives it, `ROOMOFFSET` included, so it reads `svr.rooms[3]` for the shop
/// `svr.rooms[0]`: on this level, which has no such room, the keeper never blocks.
// C: shk.c block_door
#[test]
fn block_door_asks_the_room_three_past_the_shop() {
    let (mut w, shk) = keeper_at_post();
    eshk(&mut w, shk).debit = 24;
    let mut events = Vec::new();
    assert!(!w.block_door(DOOR, &mut events));
    assert!(events.is_empty(), "{events:?}");
}

/// C shk.c:5806-5815: with `svr.rooms[3]` a shop as well, the keeper at his post blocks
/// the hero's way out of his door while she owes him, "Holmavik blocks your way!": for
/// the unpaid goods on his bill (the trace's), or a debt; owing nothing, or with him off
/// his post, she passes.
// C: shk.c block_door
#[test]
fn the_keeper_at_his_post_blocks_the_door_while_the_hero_owes() {
    let (mut w, shk) = keeper_at_post();
    let shop = w.level.rooms[0];
    w.level.rooms.extend([shop; 3]);
    assert_eq!(eshk(&mut w, shk).billct(), 1);
    let mut events = Vec::new();
    assert!(w.block_door(DOOR, &mut events));
    assert_eq!(said(&events), ["Holmavik blocks your way!"]);
    eshk(&mut w, shk).bill.clear();
    let mut events = Vec::new();
    assert!(!w.block_door(DOOR, &mut events));
    eshk(&mut w, shk).debit = 24;
    assert!(w.block_door(DOOR, &mut events));
    assert_eq!(said(&events), ["Holmavik blocks your way!"]);
    w.arena.actors[shk].coord = empty_spot(&w);
    let mut events = Vec::new();
    assert!(!w.block_door(DOOR, &mut events));
    assert!(events.is_empty(), "{events:?}");
}

/// C shk.c:4913-4919: a keeper who follows the hero and stands beside her asks for his
/// money, "Velkommen, wizard!  Didn't you forget to pay?" (the hero is a Valkyrie:
/// `Hello`, role.c:2131-2136), and not again within four turns.
// C: shk.c shk_move
#[test]
fn a_following_keeper_beside_the_hero_asks_whether_she_forgot_to_pay() {
    let (mut w, shk) = keeper_at_post();
    w.arena.actors[shk]
        .mon
        .eshk
        .as_deref_mut()
        .unwrap()
        .following = true;
    let mut events = Vec::new();
    w.shk_move(shk, &mut events);
    let lines = said(&events);
    let asked = "\"Velkommen, wizard!  Didn't you forget to pay?\"";
    assert_eq!(lines.first().map(String::as_str), Some(asked), "{lines:?}");
    assert_eq!(w.move_ctx.followmsg, w.scheduler.turn as i64);
    w.arena.actors[shk].coord = POST;
    let mut events = Vec::new();
    w.shk_move(shk, &mut events);
    let lines = said(&events);
    assert!(!lines.iter().any(|l| l == asked), "{lines:?}");
}

/// C shk.c:4903-4910: a keeper who follows another customer greets the hero, "Velkommen,
/// wizard!  I was looking for Kiwi.", stops following and stays where he is.
// C: shk.c shk_move
#[test]
fn a_keeper_who_follows_another_customer_gives_up() {
    let (mut w, shk) = keeper_at_post();
    let e = eshk(&mut w, shk);
    (e.following, e.customer) = (true, "Kiwi".into());
    let mut events = Vec::new();
    assert_eq!(w.shk_move(shk, &mut events), 0);
    assert_eq!(
        said(&events),
        ["\"Velkommen, wizard!  I was looking for Kiwi.\""]
    );
    assert!(!w.arena.actors[shk].mon.eshk.as_deref().unwrap().following);
    assert_eq!(w.arena.actors[shk].coord, POST);
}

/// C shk.c:4957-4963: with the hero on his door carrying a pick-axe, the keeper at his
/// post stays on it (`satdoor && badinv`); without one he stands aside for her
/// (shk.c:4964, 4973-4974).
// C: shk.c shk_move
#[test]
fn the_keeper_keeps_his_post_while_the_hero_on_the_door_carries_a_pick() {
    let on_door = |pick: bool| {
        let mut w = world_where("shop-pay-leave", |w| w.hero_coord() == DOOR);
        let shk = keeper(&w);
        w.arena.actors[shk].coord = POST;
        if pick {
            let pick = w.mksobj(K::PICK_AXE, false, false);
            w.addinv(pick, &mut Vec::new());
        }
        let z = w.shk_move(shk, &mut Vec::new());
        (z, w.arena.actors[shk].coord)
    };
    assert_eq!(on_door(true), (0, POST));
    let (z, at) = on_door(false);
    assert!(z > 0 && at != POST, "{z} {at:?}");
}

/// C shk.c:5428-5454: one object at no charge, quoted aloud, "<goods>, no charge!", with
/// no price asked of the bill (`get_cost`); more than one in a list, a row for each.
// C: shk.c price_quote
#[test]
fn the_keeper_quotes_goods_at_no_charge() {
    let (mut w, _) = keeper_at_post();
    let spot = empty_spot(&w);
    let apple = w.mksobj_at(K::APPLE, spot, false, false);
    w.arena.items[apple].obj.no_charge = true;
    let mut events = Vec::new();
    w.price_quote(apple, &mut events);
    let name = w.doname(apple);
    let upstart = name[..1].to_uppercase() + &name[1..];
    assert_eq!(said(&events), [format!("\"{upstart}, no charge!\"")]);
    let carrot = w.mksobj_at(K::CARROT, spot, false, false);
    let mut events = Vec::new();
    w.price_quote(carrot, &mut events);
    let shk = keeper(&w);
    let cost = w.get_cost(carrot, shk);
    let rows = [
        "Fine goods for sale:".to_string(),
        format!("{}, {cost} zorkmids", w.doname(carrot)),
        format!("{name}, no charge"),
    ];
    assert!(cost > 1);
    assert_eq!(said(&events), rows);
    w.locale = nethacked_i18n::Locale::Uk;
    let mut events = Vec::new();
    w.price_quote(carrot, &mut events);
    let said = said(&events);
    assert_eq!(said[0], "Чудовий товар на продаж:");
    assert!(said[2].ends_with(", безкоштовно"), "{said:?}");
}

/// C shk.c:5390-5400: the goods #chat asks about: the topmost object of a costly spot
/// that is no coin, while the keeper is in his shop and not angry; his post is no costly
/// spot (shk.c `costly_spot`).
// C: shk.c shop_object
#[test]
fn shop_object_is_the_goods_of_a_costly_spot_of_a_calm_keeper() {
    let (mut w, shk) = keeper_at_post();
    let spot = empty_spot(&w);
    let apple = w.mksobj_at(K::APPLE, spot, false, false);
    w.mksobj_at(K::GOLD_PIECE, spot, false, false);
    assert_eq!(w.shop_object(spot), Some(apple));
    w.mksobj_at(K::APPLE, POST, false, false);
    assert_eq!(w.shop_object(POST), None);
    w.arena.actors[shk].is_peaceful = false;
    assert_eq!(w.shop_object(spot), None);
}

/// C shk.c:5138-5172: the keeper of a shop the hero damages from inside it cries "How
/// dare you damage my shop?" and pursues her (`hot_pursuit`, shk.c: riled, following
/// her as his customer).
// C: shk.c getcad
#[test]
fn a_keeper_cries_out_at_damage_done_from_inside_and_pursues() {
    let (mut w, shk) = keeper_at_post();
    let mut events = Vec::new();
    let wall = Coord::new_unchecked(23, 2);
    w.getcad(shk, "damage", wall, true, false, false, &mut events);
    assert_eq!(said(&events), ["\"How dare you damage my shop?\""]);
    assert!(!w.arena.actors[shk].is_peaceful);
    let e = eshk(&mut w, shk);
    assert!(e.following);
    assert_eq!(e.customer, "wizard");
}

/// C shk.c:5158-5164: damage the hero does from afar, out of his shop and more than a
/// square away from it, makes the keeper shout "Who dared break my door?".
// C: shk.c getcad
#[test]
fn a_keeper_shouts_at_damage_done_from_afar() {
    let (mut w, shk) = keeper_at_post();
    let mut events = Vec::new();
    w.getcad(shk, "break", DOOR, false, false, false, &mut events);
    assert_eq!(
        said(&events),
        ["Holmavik shouts:", "\"Who dared break my door?\""]
    );
    assert!(eshk(&mut w, shk).following);
}

/// C shk.c:5908-5937: a keeper calls a female hero (a Valkyrie, `poly_gender`,
/// polyself.c:2154-2156) a "minx"; as a cry, `"Minx!  `.
// C: shk.c cad
#[test]
fn a_keeper_calls_a_female_hero_a_minx() {
    let (w, _) = keeper_at_post();
    assert_eq!(w.cad(false), "minx");
    assert_eq!(w.cad(true), "\"Minx!  ");
}

/// C shk.c:5826-5856: on his broken door, a hero who carries a pick-axe is blocked from
/// stepping diagonally into the shop beside the keeper at his post, "Holmavik blocks your
/// way!" (with `svr.rooms[3]` a shop, as C's `IS_SHOP(roomno)` reads, shk.c:5837); with
/// the door not broken, or without the pick, she passes.
// C: shk.c block_entry
#[test]
fn the_keeper_blocks_a_diagonal_entry_from_his_broken_door_with_a_pick() {
    let diagonal = Coord::new_unchecked(20, 5);
    let on_door = |pick: bool, broken: bool| {
        let mut w = world_where("shop-pay-leave", |w| w.hero_coord() == DOOR);
        let shk = keeper(&w);
        w.arena.actors[shk].coord = POST;
        let shop = w.level.rooms[0];
        w.level.rooms.extend([shop; 3]);
        if pick {
            let pick = w.mksobj(K::PICK_AXE, false, false);
            w.addinv(pick, &mut Vec::new());
        }
        if broken {
            let state = DoorState::Broken;
            w.level.set_tile(
                DOOR,
                Tile::Door {
                    state,
                    trapped: false,
                },
            );
        }
        let mut events = Vec::new();
        let blocked = w.block_entry(diagonal, &mut events);
        (blocked, said(&events))
    };
    let blocks = vec!["Holmavik blocks your way!".to_string()];
    assert_eq!(on_door(true, true), (true, blocks));
    assert_eq!(on_door(true, false), (false, vec![]));
    assert_eq!(on_door(false, true), (false, vec![]));
}

/// C do_name.c:919-936: x_monnam names a shopkeeper by shkname, "Holmavik" (whom the
/// traces' first lines name: "Holmavik drinks a purple-red potion!"); "the angry
/// Holmavik" with an adjective and "the"; an invisible one "Holmavik the invisible
/// shopkeeper". A hallucinating hero does not see him so (do_name.c:861), unless his true
/// name is asked for (SUPPRESS_HALLUCINATION).
// C: do_name.c x_monnam
#[test]
fn the_keeper_goes_by_his_own_name() {
    use nethacked_i18n::monnam::{self, x_monnam, Article, SUPPRESS_HALLUCINATION, SUPPRESS_IT};
    use nethacked_types::Locale::En;
    let (mut w, shk) = keeper_at_post();
    let view = w.monster_view(shk);
    assert_eq!(monnam::monnam_cap(&view, En), "Holmavik");
    let angry = x_monnam(&view, Article::The, Some("angry"), 0, false, En);
    assert_eq!(angry, "the angry Holmavik");
    w.arena.actors[shk].mon.minvis = true;
    let unseen = x_monnam(
        &w.monster_view(shk),
        Article::The,
        None,
        SUPPRESS_IT,
        false,
        En,
    );
    assert_eq!(unseen, "Holmavik the invisible shopkeeper");
    w.arena.actors[shk].mon.minvis = false;
    w.hero.afflictions.transient.hallucinating = 10;
    let view = w.monster_view(shk);
    let name = monnam::mon_nam(&view, En);
    assert!(!name.contains("Holmavik"), "{name}");
    let true_name = x_monnam(&view, Article::The, None, SUPPRESS_HALLUCINATION, false, En);
    assert_eq!(true_name, "Holmavik");
}
