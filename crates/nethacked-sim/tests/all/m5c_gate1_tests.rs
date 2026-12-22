//! Card F1: what gate 1's lanes do together. A vault's guard on a level
//! `mklev` made; a shop's bill through picking up, putting back, saving and
//! `#chat`; `#chat` to a temple's priest; runs into a shop and a temple.

use nethacked_arena::{ActorId, BillX, ItemId};
use nethacked_core::Reply;
use nethacked_dungeon::room::rtype::VAULT;
use nethacked_i18n::Locale;
use nethacked_sim::oracle::{self, world_from_trace};
use nethacked_sim::{ActionAst, GoldUse, RunMode, SimulationWorld, Tile, COST_CONTENTS};
use nethacked_types::{Coord, Direction};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

use crate::shk_keeper_tests::{keeper, said, world_where, POST};

const STEPS: [(Direction, i32, i32); 4] = [
    (Direction::North, 0, -1),
    (Direction::South, 0, 1),
    (Direction::West, -1, 0),
    (Direction::East, 1, 0),
];

fn walkable(w: &SimulationWorld, c: Coord) -> bool {
    matches!(
        w.level.get_tile(c),
        Tile::Room | Tile::Corr | Tile::Door { .. }
    )
}

/// The hero's next step of the shortest walk to `to`; `Wait` when `to` is
/// next to her or out of reach.
fn step_toward(w: &SimulationWorld, to: Coord) -> ActionAst {
    let mut queue = std::collections::VecDeque::from([(w.hero_coord(), None)]);
    let mut seen = std::collections::HashSet::from([w.hero_coord()]);
    while let Some((c, first)) = queue.pop_front() {
        for (d, dx, dy) in STEPS {
            let (x, y) = (c.x as i32 + dx, c.y as i32 + dy);
            let Some(n) = Coord::new(x as usize, y as usize) else {
                continue;
            };
            if n == to {
                return first.map_or(ActionAst::Wait, ActionAst::Move);
            }
            if walkable(w, n) && seen.insert(n) {
                queue.push_back((n, first.or(Some(d))));
            }
        }
    }
    ActionAst::Wait
}

fn tiles(w: &SimulationWorld) -> Vec<Tile> {
    (0..21)
        .flat_map(|y| (0..80).map(move |x| Coord::new_unchecked(x, y)))
        .map(|c| w.level.get_tile(c).clone())
        .collect()
}

/// The first level below the first, by seed, that `mklev` gave a vault, with
/// no monster on it, and a floor square of the vault.
fn generated_vault() -> (SimulationWorld, Coord) {
    for seed in 1..60 {
        let mut w = one_hero::new(seed);
        let (down, hero) = (w.level.stairs_down, w.player_id);
        w.arena.actors[hero].coord = down;
        w.step_player_action(ActionAst::Descend);
        let Some(r) = w.level.rooms.iter().find(|r| r.rtype == VAULT) else {
            continue;
        };
        let inside = (r.y1..=r.y2)
            .flat_map(|y| (r.x1..=r.x2).map(move |x| Coord::new_unchecked(x, y)))
            .find(|&c| *w.level.get_tile(c) == Tile::Room)
            .expect("a floor square");
        for m in w.fmon() {
            w.mongone(m, &mut Vec::new());
        }
        return (w, inside);
    }
    panic!("no vault in 60 seeds");
}

/// What the guard came to: `name` is her answer to him.
struct Answered {
    w: SimulationWorld,
    guard: ActorId,
    /// The level's tiles before he came.
    before: Vec<Tile>,
    said: Vec<String>,
}

/// The hero with 100 zorkmids in the vault until its guard asks her name,
/// which is on the 30th turn there, and her answer `name`.
fn guard_asks(name: &str) -> Answered {
    let (mut w, before) = guard_at_the_door(Locale::En);
    let view = w.pending_question().expect("the guard asks");
    assert_eq!(view.text, "\"Hello stranger, who are you?\" -");
    let guard = w.findgd().expect("he came in");
    let events = w.step_player_action(ActionAst::Answer(Reply::Text(name.into())));
    Answered {
        w,
        guard,
        before,
        said: said(&events),
    }
}

/// The hero with 100 zorkmids in the vault, the guard's question before her;
/// the level's tiles before he came.
pub(crate) fn guard_at_the_door(locale: Locale) -> (SimulationWorld, Vec<Tile>) {
    let (mut w, inside) = generated_vault();
    w.locale = locale;
    w.teleds(inside, &mut Vec::new());
    w.move_update(false);
    w.player_gold = 100;
    while w.hero_rooms.uinvault < 29 {
        assert!(w.findgd().is_none(), "no guard before the 30th turn");
        w.step_player_action(ActionAst::Wait);
    }
    let before = tiles(&w);
    let events = w.step_player_action(ActionAst::Wait);
    // the 30th turn, and one more for the guard who came in
    assert_eq!(w.hero_rooms.uinvault, 31);
    let lines = said(&events);
    assert_eq!(lines.len(), 1, "{lines:?}");
    if locale == Locale::En {
        assert_eq!(lines[0], "Suddenly one of the Vault's guards enters!");
    }
    (w, before)
}

/// She drops her gold and walks after the guard until he is gone; what was
/// said on the way, C `look_here`'s line of each gold she stepped on in their
/// order, and his last square.
fn follow(w: &mut SimulationWorld, guard: ActorId) -> (Vec<String>, Vec<String>, Coord) {
    let drop = ActionAst::Gold(GoldUse::Drop { count: None });
    let mut lines = said(&w.step_player_action(drop));
    let mut looks = Vec::new();
    let mut last = w.arena.actors[guard].coord;
    for _ in 0..80 {
        let at = w.arena.actors[guard].coord;
        // C parks the guard at <0,0> while his corridor stands
        if at.x == 0 {
            break;
        }
        last = at;
        let step = step_toward(w, at);
        let from = w.hero_coord();
        lines.extend(said(&w.step_player_action(step)));
        let here = w.hero_coord();
        if let (true, [gold]) = (here != from, &w.arena.items_at_floor(here)[..]) {
            let gold = &w.arena.items[*gold];
            assert_eq!(gold.name, "gold piece");
            looks.push(format!("You see here {} gold pieces.", gold.quantity));
        }
    }
    assert_eq!(w.arena.actors[guard].coord.x, 0, "{lines:?}");
    (lines, looks, last)
}

// C: vault.c invault, gd_move
#[test]
fn a_guard_of_a_generated_level_leads_the_hero_out_of_its_vault() {
    let Answered {
        mut w,
        guard,
        before,
        said: lines,
    } = guard_asks("Fred");
    assert_eq!(
        lines,
        [
            "\"I don't know you.\"",
            "\"Most likely all your gold was stolen from this vault.\"",
            "\"Please drop that gold and follow me.\"",
        ]
    );
    let (lines, looks, end) = follow(&mut w, guard);
    assert_eq!(w.player_gold, 0);
    // her gold lies in the vault: no incantation moves it there
    let first = "You drop 100 gold pieces.".to_string();
    let last = "Suddenly, the guard disappears.".to_string();
    // she may cross the gold of the vault on her way
    assert_eq!(lines, [vec![first], looks, vec![last]].concat());
    leave_corridor(&mut w, guard, end, &before);
    assert!(w.arena.actors.get(guard).is_none_or(|g| !g.mon.isgd));
    assert!(w.findgd().is_none());
    assert_eq!(w.vault_occupied(&w.hero_rooms.urooms[..1]), 0);
    assert_eq!(tiles(&w), before, "his corridor is gone");
}

/// On to where the guard was last, then off his corridor to what was floor
/// before he came.
fn leave_corridor(w: &mut SimulationWorld, guard: ActorId, end: Coord, before: &[Tile]) {
    for _ in 0..40 {
        if w.arena.actors.get(guard).is_none_or(|g| !g.mon.isgd) {
            break;
        }
        let off = STEPS.iter().find_map(|&(d, dx, dy)| {
            let c = w.hero_coord();
            let n = Coord::new((c.x as i32 + dx) as usize, (c.y as i32 + dy) as usize)?;
            matches!(before[n.y * 80 + n.x], Tile::Room | Tile::Corr).then_some(ActionAst::Move(d))
        });
        let step = match step_toward(w, end) {
            ActionAst::Wait if w.hero_coord() != end => ActionAst::Move(toward(w, end)),
            ActionAst::Wait => off.unwrap_or(ActionAst::Wait),
            step => step,
        };
        w.step_player_action(step);
    }
}

/// The direction of the square next to the hero that `to` is.
fn toward(w: &SimulationWorld, to: Coord) -> Direction {
    let c = w.hero_coord();
    let next = |&(_, dx, dy): &(Direction, i32, i32)| {
        (c.x as i32 + dx, c.y as i32 + dy) == (to.x as i32, to.y as i32)
    };
    STEPS.iter().find(|s| next(s)).expect("next to her").0
}

// C: vault.c invault: "Croesus", while he has not died
#[test]
fn a_guard_of_a_generated_level_leaves_croesus_be() {
    let mut came = guard_asks("Croesus");
    assert_eq!(
        came.said,
        ["\"Oh, yes, of course.  Sorry to have disturbed you.\""]
    );
    assert_eq!(came.w.arena.actors[came.guard].hp, 0, "mongone");
    assert!(came.w.findgd().is_none());
}

/// The hero of shop-general on the store's gloves (24 zorkmids), picked up.
fn gloves_picked_up() -> (SimulationWorld, ItemId) {
    let mut w = world_where("shop-general", |w| {
        let gloves = w.arena.items_at_floor(w.hero_coord()).into_iter().next();
        gloves.is_some() && w.clone().costly_spot(w.hero_coord())
    });
    let gloves = w.arena.items_at_floor(w.hero_coord())[0];
    w.step_player_action(ActionAst::PickUp);
    (w, gloves)
}

fn bill(w: &SimulationWorld) -> Vec<BillX> {
    let eshk = w.arena.actors[keeper(w)].mon.eshk.as_deref();
    eshk.expect("a shopkeeper").bill.clone()
}

fn entry(w: &SimulationWorld, obj: ItemId) {
    let b = bill(w);
    let o_id = w.arena.items[obj].obj.o_id;
    assert_eq!(b.len(), 1);
    assert_eq!((b[0].bo_id, b[0].price, b[0].bquan), (o_id, 24, 1));
    assert!(w.arena.items[obj].obj.unpaid);
}

// C: shk.c addtobill, sellobj (subfrombill), shk_move
#[test]
fn a_bill_has_one_entry_then_none_then_one_and_the_keeper_stands_in_the_door() {
    let (mut w, gloves) = gloves_picked_up();
    let shk = keeper(&w);
    entry(&w, gloves);
    let idx = w.invent().iter().position(|&i| i == gloves).unwrap();
    w.step_player_action(ActionAst::Drop(idx));
    assert!(bill(&w).is_empty() && !w.arena.items[gloves].obj.unpaid);
    w.step_player_action(ActionAst::PickUp);
    entry(&w, gloves);
    // her way to the door is the post, inside it: she steps up beside it
    // and stays, without bumping him (which is `dopay`)
    w.step_player_action(ActionAst::Move(Direction::South));
    for _ in 0..6 {
        w.step_player_action(ActionAst::Wait);
        assert_eq!(w.arena.actors[shk].coord, POST);
    }
    assert_eq!(w.hero_coord(), Coord::new_unchecked(22, 5));
    entry(&w, gloves);
}

// C: save.c saveshk, restore.c
#[test]
fn a_hero_with_an_unpaid_object_is_the_same_after_save_and_load() {
    let (w, gloves) = gloves_picked_up();
    let json = w.to_save_json().unwrap();
    let back = SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    entry(&back, gloves);
    assert_eq!(bill(&back), bill(&w));
    let shk = keeper(&w);
    let (was, is) = (&w.arena.actors[shk], &back.arena.actors[shk]);
    assert_eq!(is.mon.eshk, was.mon.eshk);
    assert_eq!(
        (is.coord, is.is_peaceful, is.mon.isshk),
        (was.coord, was.is_peaceful, was.mon.isshk)
    );
    assert_eq!(back.hero_rooms.ushops, w.hero_rooms.ushops);
    let cost = w.unpaid_cost(gloves, COST_CONTENTS);
    assert_eq!(back.unpaid_cost(gloves, COST_CONTENTS), cost);
    assert_eq!(cost, 24);
}

// C: shk.c shk_chat
#[test]
fn chatting_to_the_keeper_names_what_she_owes() {
    let (mut w, _) = gloves_picked_up();
    let shk = keeper(&w);
    assert_eq!(w.arena.actors[shk].coord, POST, "beside her, southwest");
    assert_eq!(w.hero_coord(), Coord::new_unchecked(22, 4));
    let lines = said(&w.step_player_action(ActionAst::Chat(Direction::SouthWest)));
    let want = "Holmavik says that your bill comes to 24 zorkmids.";
    assert_eq!(lines, [want]);
}

fn priests_coins(w: &SimulationWorld) -> u32 {
    let priest = w
        .fmon()
        .into_iter()
        .find(|&m| w.arena.actors[m].mon.ispriest);
    let pack = w.minvent(priest.expect("a priest")).into_iter();
    pack.filter(|&o| w.arena.items[o].name == "gold piece")
        .map(|o| w.arena.items[o].quantity)
        .sum()
}

/// The hero of the scene with `gold`, inside its temple just south of its
/// priest, and `#chat`s north.
fn priest_chat(scene: &str, gold: u32) -> (SimulationWorld, Vec<String>) {
    let mut w = world_from_trace(&oracle::load(scene));
    let priest = w
        .fmon()
        .into_iter()
        .find(|&m| w.arena.actors[m].mon.ispriest)
        .expect("a priest");
    let at = w.arena.actors[priest].coord;
    let hero = w.player_id;
    w.arena.actors[hero].coord = Coord::new_unchecked(at.x, at.y + 1);
    w.move_update(false);
    w.player_gold = gold;
    let lines = said(&w.step_player_action(ActionAst::Chat(Direction::North)));
    (w, lines)
}

// C: priest.c priest_talk, minion.c bribe
#[test]
fn chatting_to_a_priest_with_gold_asks_for_a_contribution() {
    for (scene, who) in [
        ("temple-coaligned", "priest of Odin"),
        ("temple-cross", "priestess of Tyr"),
    ] {
        let (mut w, mut lines) = priest_chat(scene, 3000);
        // Escape is an offer of 0
        lines.extend(said(&w.step_player_action(ActionAst::Answer(Reply::Quit))));
        let want = [
            format!("The {who} asks you for a contribution for the temple."),
            "You refuse.".to_string(),
            "\"Thou shalt regret thine action!\"".to_string(),
        ];
        assert_eq!(lines, want, "{scene}");
        assert_eq!(w.player_gold, 3000);
    }
}

// C: priest.c priest_talk: "if (!money_cnt(gi.invent))"
#[test]
fn chatting_to_a_priest_without_gold_is_alms_or_no_interest() {
    let (w, lines) = priest_chat("temple-cross", 0);
    assert_eq!(lines, ["The priestess of Tyr is not interested."]);
    assert_eq!(w.player_gold, 0);
    // the trace's priest carries gold, and `money2u` brings it to her
    let before = world_from_trace(&oracle::load("temple-coaligned"));
    let had = priests_coins(&before);
    let (w, lines) = priest_chat("temple-coaligned", 0);
    assert_eq!(lines, ["The priest of Odin gives you two bits for an ale."]);
    assert_eq!(w.player_gold, 2);
    assert_eq!(priests_coins(&w), had - 2);
}

/// Three shifted runs north: where the first ends, and every line of all.
fn runs_north(w: &mut SimulationWorld) -> (Coord, Vec<String>) {
    let run = ActionAst::Run(Direction::North, RunMode::Shift);
    let mut lines = said(&w.step_player_action(run.clone()));
    let first = w.hero_coord();
    for _ in 0..2 {
        lines.extend(said(&w.step_player_action(run.clone())));
    }
    (first, lines)
}

fn count(lines: &[String], part: &str) -> usize {
    lines.iter().filter(|l| l.contains(part)).count()
}

// C: hack.c domove_core (a run stops on a door), lookaround; shk.c u_entered_shop
#[test]
fn a_run_into_a_shop_stops_on_its_door_and_the_keeper_greets_once() {
    for y in [8, 7] {
        let start = Coord::new_unchecked(21, y);
        let mut w = world_where("shop-pay-leave", |w| w.hero_coord() == start);
        let (first, lines) = runs_north(&mut w);
        assert_eq!(first, crate::shk_keeper_tests::DOOR, "from {y}");
        let welcome = "Welcome to Holmavik's general store!";
        assert_eq!(count(&lines, welcome), 1, "{lines:?}");
    }
}

// C: hack.c domove_core (a run stops on a door); priest.c intemple
#[test]
fn a_run_into_a_temple_stops_on_its_door_and_the_priest_greets_once() {
    for scene in ["temple-coaligned", "temple-cross"] {
        let mut w = world_from_trace(&oracle::load(scene));
        let (first, lines) = runs_north(&mut w);
        assert_eq!(first, Coord::new_unchecked(21, 6), "{scene}");
        assert!(matches!(w.level.get_tile(first), Tile::Door { .. }));
        assert_eq!(count(&lines, "intones:"), 1, "{lines:?}");
        assert_eq!(count(&lines, "Pilgrim, you enter a"), 1, "{lines:?}");
    }
}
