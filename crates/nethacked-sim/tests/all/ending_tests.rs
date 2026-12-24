//! M6c E1: the end of the game: the replays of the `end-*` traces of C, and one hero's way from
//! the vibrating square to her own altar.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/made.rs"]
mod support_made;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::{ActionAst, Reply};
use nethacked_data::ItemKindId as K;
use nethacked_sim::end::EndHow;
use nethacked_sim::oracle::{self, replay_turns_from, TraceEvent, TurnReport};
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::{BranchId, Coord, Direction, Tile, TrapType};

use walk::{give, room, HERO};

fn replay(name: &str) -> TurnReport {
    replay_turns_from(&oracle::load(name), |w| {
        if name == "end-portal-water" {
            // the driver moved her beside the portal since the last movebubbles
            w.water.hero_bubble = Some(0);
        }
    })
}

// C: do.c goto_level, final_level; minion.c gain_guardian_angel, lose_guardian_angel;
// mplayer.c mk_mplayer; pray.c offer_real_amulet, offer_fake_amulet, offer_too_soon
#[test]
fn the_traces_of_the_end_agree_whole() {
    for (name, commands) in [
        ("end-up-stairs", 2),
        ("end-up-potion", 2),
        ("end-portal-air", 2),
        ("end-portal-earth", 2),
        ("end-portal-water", 2),
        ("end-portal-fire", 2),
        ("end-astral-worthy", 2),
        ("end-astral-worthy-pet", 2),
        ("end-astral-unworthy", 2),
        ("end-astral-conflict", 2),
        ("end-astral-angel", 10),
        ("end-offer-own", 1),
        ("end-offer-other", 1),
        ("end-offer-chaos", 1),
        ("end-offer-low", 1),
        ("end-offer-low-other", 1),
        ("end-fake-unknown-high", 1),
        ("end-fake-unknown-low", 1),
        ("end-fake-unknown-other", 1),
    ] {
        let r = replay(name);
        let done = (r.agreed, r.played, r.stopped.is_none());
        assert_eq!(done, (commands, commands, true), "{name}: {}", r.summary());
    }
}

/// The other six stop where C goes on into what the engine has not: `can_make_bones`' draw
/// (bones.c, M8), `desecrate_altar` and `gods_upset` (pray.c, M7), and the level teleport of the
/// debug mode with its question to the wizard (teleport.c `scrolltele`).
#[test]
fn the_other_traces_of_the_end_stop_at_a_named_call() {
    let bones = "C made 1 draws Rust did not";
    for (name, agreed, stub, text) in [
        ("end-offer-moloch", 0, None, bones),
        ("end-offer-moloch-life", 0, None, bones),
        (
            "end-fake-known-high",
            0,
            Some("gods_upset"),
            "at angrygods pray.c:725",
        ),
        (
            "end-fake-known-low",
            0,
            Some("gods_upset"),
            "at angrygods pray.c:725",
        ),
        (
            "end-fake-known-other",
            0,
            Some("desecrate_altar"),
            "at godvoice pray.c:1425",
        ),
    ] {
        let r = replay(name);
        let d = r.difference.as_ref().expect(name);
        assert_eq!((r.agreed, d.stub), (agreed, stub), "{name}");
        assert!(d.text.ends_with(text), "{name}: {}", d.text);
    }
    for name in ["end-offer-moloch", "end-offer-moloch-life"] {
        let t = oracle::load(name);
        let site = |e: &TraceEvent| match e {
            TraceEvent::Rng(draw) => Some(draw.site.clone()),
            _ => None,
        };
        let last = t.events.iter().rev().find_map(site).unwrap();
        assert!(last.starts_with("can_make_bones"), "{name}: {last}");
    }
}

fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<GameEvent> {
    let pid = w.player_id;
    let hero = &mut w.arena.actors[pid];
    (hero.hp, hero.max_hp) = (900, 900);
    w.step_player_action(action)
}

fn index(w: &SimulationWorld, obj: ItemId) -> usize {
    w.invent().iter().position(|i| *i == obj).unwrap()
}

/// A square beside `to` where she can stand; she goes to it, and nobody else is on the level.
fn beside(w: &mut SimulationWorld, to: Coord) -> Direction {
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    // the way to it, and the way back from it
    let ways = [
        (Direction::East, Direction::West),
        (Direction::West, Direction::East),
        (Direction::North, Direction::South),
        (Direction::South, Direction::North),
    ];
    let free = |c: &Coord| w.level.is_passable(*c) && !w.level.traps.contains_key(c);
    let mut ways = ways.into_iter();
    let way = ways.find_map(|(dir, back)| Some((dir, to.step(back).filter(free)?)));
    let (dir, from) = way.expect("a way to it");
    w.arena.actors[pid].coord = from;
    dir
}

fn squares() -> impl Iterator<Item = Coord> {
    (1..79).flat_map(|x| (0..21).map(move |y| Coord::new_unchecked(x, y)))
}

/// She does the ritual on the vibrating square; the stairs to the sanctum are under her.
fn ritual(w: &mut SimulationWorld) {
    let bell = give(w, w.player_id, K::BELL_OF_OPENING);
    w.arena.items[bell].enchantment = 3;
    ritual_with(w, bell);
}

fn ritual_with(w: &mut SimulationWorld, bell: ItemId) {
    let here = Coord::new_unchecked(HERO.0, HERO.1);
    w.vibrating_square = Some(here);
    let pid = w.player_id;
    let [holder, book] =
        [K::CANDELABRUM_OF_INVOCATION, K::SPE_BOOK_OF_THE_DEAD].map(|kind| give(w, pid, kind));
    let item = &mut w.arena.items[holder];
    (item.enchantment, item.obj.age) = (7, 400);
    act(w, ActionAst::Apply(index(w, holder)));
    act(w, ActionAst::Apply(index(w, bell)));
    act(w, ActionAst::Read(index(w, book)));
    assert_eq!(*w.level.get_tile(here), Tile::Stairs { up: false });
}

/// She carries the Amulet of the sanctum, which its high priest bore.
fn takes_the_amulet(w: &mut SimulationWorld) -> ItemId {
    let is_amulet = |i: &ItemId| w.otyp(*i) == Some(K::AMULET_OF_YENDOR);
    let amulet = w.arena.items.keys().find(is_amulet).expect("the Amulet");
    let bearer = w
        .arena
        .actors
        .keys()
        .find(|&m| w.arena.items_carried_by(m).contains(&amulet));
    assert!(bearer.is_some_and(|m| m != w.player_id));
    w.arena.items[amulet].location = ItemLocation::CarriedBy(w.player_id);
    w.attack.made_amulet = true;
    amulet
}

/// GR27-1: a Bell with no charge left opens no way; a scroll of charging gives it one.
// C: read.c seffect_charging, recharge; apply.c use_bell; spell.c deadbook
#[test]
fn a_charged_bell_opens_the_way_to_the_sanctum() {
    let mut w = room();
    w.moveloop.debug_hunger = true;
    support_made::stand_at_invocation(&mut w);
    let pid = w.player_id;
    let bell = give(&mut w, pid, K::BELL_OF_OPENING);
    w.arena.items[bell].enchantment = 0;
    let scroll = give(&mut w, pid, K::SCR_CHARGING);
    let read = ActionAst::Read(index(&w, scroll));
    act(&mut w, read);
    let mut w = saved_and_loaded(&w);
    let letter = w.inv_letter(bell).to_string();
    act(&mut w, ActionAst::Answer(Reply::Text(letter)));
    assert_eq!(w.arena.items[bell].enchantment, 1);
    ritual_with(&mut w, bell);
    act(&mut w, ActionAst::Descend);
    stands_on(&w, "sanctum");
}

fn saved_and_loaded(w: &SimulationWorld) -> SimulationWorld {
    let saved = w.to_save_json().unwrap();
    let rules = std::sync::Arc::clone(&w.ruleset);
    SimulationWorld::from_save_json(&saved, rules, &w.ruleset_ref).unwrap()
}

fn stands_on(w: &SimulationWorld, name: &str) {
    let here = (w.current_branch, w.depth);
    assert_eq!(here, support_made::level_called(w, name), "{name}");
    assert!(w.game_end().is_none(), "{name}");
}

fn portal(w: &SimulationWorld) -> Option<Coord> {
    let mut traps = w.level.traps.iter();
    let found = traps.find(|(_, t)| t.trap_type == TrapType::MagicPortal);
    found.map(|(&c, _)| c)
}

/// She steps into the portal of `plane`; the air may turn her back.
fn leaves_by_the_portal(w: &mut SimulationWorld, plane: &str) {
    stands_on(w, plane);
    let here = w.depth;
    for _ in 0..50 {
        let to = portal(w).expect(plane);
        let dir = beside(w, to);
        act(w, ActionAst::Move(dir));
        if w.depth != here {
            return;
        }
    }
    panic!("no way out of {plane}");
}

/// The whole of the way, but that she is set beside the next goal of every level.
// C: spell.c deadbook, do.c dodown, doup, goto_level, trap.c domagicportal, pray.c dosacrifice
#[test]
fn from_the_vibrating_square_to_her_own_altar() {
    let mut w = room();
    w.moveloop.debug_hunger = true;
    support_made::stand_at_invocation(&mut w);
    ritual(&mut w);
    act(&mut w, ActionAst::Descend);
    stands_on(&w, "sanctum");
    let amulet = takes_the_amulet(&mut w);

    (w.current_branch, w.depth) = (BranchId::DungeonsOfDoom, 1);
    let here = w.arena.actors[w.player_id].coord;
    support_made::stairs_at(&mut w, here, true);
    act(&mut w, ActionAst::Ascend);
    act(&mut w, ActionAst::Answer(Reply::Yes)); // "Still climb?"
    for plane in ["earth", "air", "fire", "water"] {
        leaves_by_the_portal(&mut w, plane);
    }
    stands_on(&w, "astral");
    let own = w.arena.actors[w.player_id].alignment;
    let altar = squares().find(|&c| w.level.get_tile(c).altar_of() == Some((own, true)));
    let dir = beside(&mut w, altar.expect("her altar"));
    // the portal has stunned her; the way is clear, for nobody else is there now
    let stunned = |w: &SimulationWorld| w.hero.afflictions.transient.stunned > 0;
    for _ in 0..50 {
        if stunned(&w) {
            act(&mut w, ActionAst::Wait);
        }
    }
    act(&mut w, ActionAst::Move(dir));
    // a temple without its priest may frighten her out of moving
    while w.hero.afflictions.transient.helpless > 0 {
        act(&mut w, ActionAst::Wait);
    }
    let offer = ActionAst::Sacrifice(index(&w, amulet));
    let mut again = saved_and_loaded(&w);
    let events = act(&mut w, offer.clone());
    assert!(events.contains(&GameEvent::Victory));
    assert_eq!(w.game_end().map(|e| e.how), Some(EndHow::Ascended));

    // a game saved before the altar goes on the same, and a won one stays won
    assert_eq!(act(&mut again, offer), events);
    let won = saved_and_loaded(&again);
    assert!(won.plight.uevent.ascended && won.plight.uevent.invoked);
}
