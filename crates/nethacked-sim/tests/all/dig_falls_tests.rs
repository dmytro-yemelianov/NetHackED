//! M6a D2: pushed boulders, falling, buried and scattered objects, for the
//! lines of C that no trace reaches (tests/oracle/coverage.tsv).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::{ActionAst, GoldUse};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_sim::carry_over::{migr, MigratingObj};
use nethacked_sim::mon_types::MmFlags;
use nethacked_sim::sight::UTrapType;
use nethacked_sim::{Buc, GameEvent, ObjectTimerKind, ObjectTimerTarget, SimulationWorld};
use nethacked_types::{BranchId, Coord, Direction, PolymorphForm, Tile, TrapType};

#[path = "support/bill.rs"]
#[allow(dead_code)]
mod bill;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use walk::{at, drop_at, give, grant, room, set_trap, spawn, HERO};

fn lines(events: &[GameEvent]) -> Vec<String> {
    let text = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(text).collect()
}

fn has(said: &[String], text: &str) -> bool {
    said.iter().any(|t| t == text)
}

fn there(dx: isize, dy: isize) -> Coord {
    at(
        HERO.0.wrapping_add_signed(dx),
        HERO.1.wrapping_add_signed(dy),
    )
}

/// The hero, who carries too much to squeeze anywhere, and a boulder in the
/// east.
fn pusher() -> (SimulationWorld, ItemId) {
    let mut w = room();
    let hero = w.player_id;
    give(&mut w, hero, K::HEAVY_IRON_BALL);
    let boulder = drop_at(&mut w, there(1, 0), K::BOULDER);
    (w, boulder)
}

fn step(w: &mut SimulationWorld, dir: Direction) -> Vec<String> {
    lines(&w.step_player_action(ActionAst::Move(dir)))
}

fn east(w: &mut SimulationWorld) -> Vec<String> {
    step(w, Direction::East)
}

fn floor_of(w: &SimulationWorld, obj: ItemId) -> Option<Coord> {
    match w.arena.items.get(obj)?.location {
        ItemLocation::Floor(at) => Some(at),
        _ => None,
    }
}

/// The first of `n` worlds in which `play` finds what it looks for.
fn some_world<T>(n: u64, play: impl Fn(u64) -> Option<T>) -> T {
    (0..n).find_map(play).expect("it never came")
}

fn reseed(w: &mut SimulationWorld, seed: u64) {
    use rand::SeedableRng;
    w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
}

const WITH_EFFORT: &str = "With great effort you move the boulder.";
const IN_VAIN: &str = "You try to move the boulder, but in vain.";

// C: hack.c moverock_core: she learns of it first; dopush
#[test]
fn a_blind_hero_feels_the_boulder_before_she_pushes_it() {
    let (mut w, boulder) = pusher();
    w.level.memory.clear();
    grant(&mut w, Prop::Blinded);
    assert_eq!(east(&mut w), ["That feels like a boulder."]);
    assert_eq!(w.hero_coord(), there(0, 0));
    assert!(has(&east(&mut w), WITH_EFFORT));
    assert_eq!(floor_of(&w, boulder), Some(there(2, 0)));
    assert_eq!(w.hero_coord(), there(1, 0));
}

// C: hack.c moverock_core, context.nopick
#[test]
fn the_m_prefix_does_not_push() {
    let go =
        |w: &mut SimulationWorld| lines(&w.step_menu_requested(ActionAst::Move(Direction::East)));
    let (mut w, boulder) = pusher();
    assert!(has(&go(&mut w), "There is a boulder in your way."));
    assert_eq!(w.hero_coord(), there(0, 0));
    let hero = w.player_id;
    for item in w.arena.items_carried_by(hero) {
        w.arena.items.remove(item);
    }
    assert!(has(
        &go(&mut w),
        "You squeeze yourself against the boulder."
    ));
    assert_eq!(w.hero_coord(), there(1, 0));
    assert_eq!(floor_of(&w, boulder), Some(there(1, 0)));
}

// C: hack.c moverock_core, Levitation
#[test]
fn a_floating_hero_has_no_leverage() {
    let (mut w, boulder) = pusher();
    grant(&mut w, Prop::Levitation);
    let line = "You don't have enough leverage to push the boulder.";
    assert!(has(&east(&mut w), line));
    assert_eq!(floor_of(&w, boulder), Some(there(1, 0)));
}

/// The hero in the form of `m`.
fn becomes(w: &mut SimulationWorld, m: M) {
    w.hero.polymorph = Some(PolymorphForm {
        monster_id: usize::from(m.0),
        hp: 50,
        max_hp: 50,
        duration: 500,
    });
}

// C: hack.c cannot_push; moverock_core, verysmall
#[test]
fn a_giant_steps_over_and_a_tiny_one_squeezes() {
    let (mut w, boulder) = pusher();
    w.level.set_tile(there(2, 0), Tile::Stone);
    becomes(&mut w, M::HILL_GIANT);
    let said = east(&mut w);
    let over = "However, you maneuver over it and could pick it up.";
    assert!(has(&said, IN_VAIN) && has(&said, over), "{said:?}");
    assert_eq!(w.hero_coord(), there(1, 0));
    assert_eq!(floor_of(&w, boulder), Some(there(1, 0)));

    let (mut w, _) = pusher();
    becomes(&mut w, M::HILL_GIANT);
    assert!(has(
        &east(&mut w),
        "With little effort you move the boulder."
    ));

    let (mut w, _) = pusher();
    becomes(&mut w, M::NEWT);
    let said = east(&mut w);
    assert!(has(&said, "You're too small to push that boulder."));
    let small = "However, you can squeeze yourself into a small opening.";
    assert!(has(&said, small), "{said:?}");
    assert_eq!(w.hero_coord(), there(1, 0));
}

// C: hack.c moverock_core, Sokoban
#[test]
fn sokobans_boulders_do_not_roll_diagonally() {
    let (mut w, boulder) = pusher();
    w.level.flags.sokoban_rules = true;
    let set = |w: &mut SimulationWorld, c| w.arena.set_location(boulder, ItemLocation::Floor(c));
    set(&mut w, there(1, 1));
    let said = step(&mut w, Direction::SouthEast);
    let line = "The boulder won't roll diagonally on this floor.";
    assert!(has(&said, line), "{said:?}");
    assert_eq!(w.hero_coord(), there(0, 0));
    set(&mut w, there(1, 0));
    assert!(has(&east(&mut w), WITH_EFFORT));
}

// C: hack.c moverock_core, next_boulder
#[test]
fn the_second_boulder_of_a_pile_is_the_next_one() {
    let (mut w, first) = pusher();
    let top = drop_at(&mut w, there(1, 0), K::BOULDER);
    let said = east(&mut w);
    let next = "You try to move the next boulder, but in vain.";
    assert_eq!(said[..2], [WITH_EFFORT, next]);
    assert_eq!(w.hero_coord(), there(0, 0));
    let mut lie = [floor_of(&w, first), floor_of(&w, top)];
    lie.sort();
    assert_eq!(lie, [Some(there(1, 0)), Some(there(2, 0))]);
}

// C: hack.c moverock_core, You_hear and map_invisible
#[test]
fn she_hears_whom_she_does_not_see_behind_the_boulder() {
    let (mut w, _) = pusher();
    let orc = spawn(&mut w, M::HILL_ORC, there(2, 0));
    w.arena.actors[orc].mon.minvis = true;
    let said = east(&mut w);
    let want = [
        "You hear a monster behind the boulder.",
        "Perhaps that's why you cannot move it.",
    ];
    assert_eq!(said[..2], want);
    assert!(w.level.remembered_unseen.contains(&there(2, 0)));
}

// C: hack.c revive_nasty
#[test]
fn a_rider_under_the_boulders_way_gets_up() {
    let (mut w, boulder) = pusher();
    let on = ItemLocation::Floor(there(2, 0));
    let body = w.ruleset.create_corpse_record("Famine", on).unwrap();
    let body = w.arena.spawn_item(body);
    let said = east(&mut w);
    assert!(has(&said, "You sense movement on the other side."));
    assert!(!w.arena.items.contains_key(body));
    assert_eq!(floor_of(&w, boulder), Some(there(1, 0)));
}

// C: hack.c moverock_core, LANDMINE; explode.c scatter, MAY_FRACTURE
#[test]
fn a_boulder_on_a_mine_falls_apart() {
    let said = some_world(20, |seed| {
        let (mut w, boulder) = pusher();
        reseed(&mut w, seed);
        set_trap(&mut w, there(2, 0), TrapType::Landmine);
        let said = east(&mut w);
        let rocks = w.arena.items.get(boulder);
        rocks
            .is_some_and(|b| b.name.contains("rock"))
            .then_some(said)
    });
    assert_eq!(said[0], "KAABLAMM!!!  The boulder triggers a land mine.");
    assert_eq!(said[1], "The boulder breaks apart.");
}

// C: hack.c dopush, addtobill
#[test]
fn a_boulder_pushed_out_of_the_shop_is_on_the_bill() {
    let (mut w, boulder) = pusher();
    let shk = bill::shopkeeper(&mut w, there(-1, 0));
    bill::in_shop(&mut w, shk);
    w.level.flags.has_shop = true;
    let (dnum, dlevel) = (w.current_branch as i16, w.depth as i16);
    let eshk = w.arena.actors[shk].mon.eshk.as_mut().unwrap();
    (eshk.shoplevel.dnum, eshk.shoplevel.dlevel) = (dnum, dlevel);
    w.arena.items[boulder].obj.o_id = 77;
    let said = east(&mut w);
    assert!(has(&said, WITH_EFFORT), "{said:?}");
    let bill = bill::bill(&w, shk);
    assert!(bill.iter().any(|b| b.bo_id == 77), "{said:?} {bill:?}");
}

/// The hero hovers over a hole and drops `kind`.
fn over_a_hole(seed: u64, kind: K) -> (SimulationWorld, ItemId, Vec<String>) {
    let mut w = room();
    reseed(&mut w, seed);
    let hero = w.player_id;
    let obj = give(&mut w, hero, kind);
    grant(&mut w, Prop::Flying);
    set_trap(&mut w, there(0, 0), TrapType::Hole);
    let said = lines(&w.step_player_action(ActionAst::Drop(0)));
    (w, obj, said)
}

// C: dokick.c ship_object, otransit_msg, obj_delivery
#[test]
fn what_is_dropped_into_a_hole_waits_below() {
    let (mut w, dagger, said) = some_world(20, |seed| {
        let (w, obj, said) = over_a_hole(seed, K::DAGGER);
        (w.arena.items[obj].location == ItemLocation::Migrating).then_some((w, obj, said))
    });
    assert!(has(&said, "The dagger falls through the hole."), "{said:?}");
    assert_eq!(w.carry.migrating_objs[0].item, dagger);
    w.hero_props.get_mut(Prop::Flying).extrinsic = 0;
    let depth = w.depth;
    w.step_player_action(ActionAst::Descend); // and she jumps after it
    assert_eq!(w.depth, depth + 1);
    assert!(w.carry.migrating_objs.is_empty());
    assert!(floor_of(&w, dagger).is_some());
}

// C: dokick.c ship_object: glass does not survive the fall
#[test]
fn a_potion_shatters_below() {
    some_world(30, |seed| {
        let (w, potion, said) = over_a_hole(seed, K::POT_WATER);
        let gone = !w.arena.items.contains_key(potion);
        (gone && has(&said, "You hear a muffled crash.")).then_some(())
    });
}

// C: apply.c use_bell; dig.c buried_ball_to_freedom
#[test]
fn a_blessed_bell_frees_her_from_the_buried_ball() {
    let mut w = room();
    let ball = drop_at(&mut w, there(1, 1), K::HEAVY_IRON_BALL);
    w.arena
        .set_location(ball, ItemLocation::Buried(there(1, 1)));
    (w.plight.utrap, w.plight.utraptype) = (20, UTrapType::BuriedBall);
    let hero = w.player_id;
    let bell = give(&mut w, hero, K::BELL_OF_OPENING);
    let item = &mut w.arena.items[bell];
    (item.enchantment, item.buc) = (3, Buc::Blessed);
    let said = lines(&w.step_player_action(ActionAst::Apply(0)));
    assert!(has(&said, "Something opens..."), "{said:?}");
    assert_eq!(w.plight.utrap, 0);
    assert_eq!(floor_of(&w, ball), Some(there(1, 1)));
}

// C: hack.c disturb_buried_zombies
#[test]
fn a_rolling_boulder_wakes_a_buried_zombie() {
    let (mut w, _) = pusher();
    let grave = ItemLocation::Buried(there(1, 1));
    let body = w.ruleset.create_corpse_record("human", grave).unwrap();
    let body = w.arena.spawn_item(body);
    let target = ObjectTimerTarget::Active(body);
    w.start_object_timer(target, ObjectTimerKind::ZombifyMon, 90)
        .unwrap();
    east(&mut w);
    let left = w.stop_object_timer(target, ObjectTimerKind::ZombifyMon);
    // two thirds of 90 for the boulder, two thirds of that for her own heavy
    // step, less the turn that passed
    assert_eq!(left, Some(39));
}

// C: dokick.c deliver_obj_to_mon; do_name.c rndorcname, christen_orc
#[test]
fn an_orc_of_the_mines_gets_the_stolen_goods_and_a_name() {
    let mut w = room();
    w.current_branch = BranchId::GnomishMines;
    let loot = drop_at(&mut w, there(1, 1), K::DAGGER);
    w.arena.items[loot].obj.oname = Some("gorbags".into());
    w.arena.items[loot].location = ItemLocation::Migrating;
    w.carry.migrating_objs.push(MigratingObj {
        item: loot,
        dst: (0, 0),
        from: (0, 0),
        flags: migr::TO_SPECIES,
        place: None,
        species: Some(nethacked_data::mflags::M2_ORC as i32),
    });
    let orc = Some(usize::from(M::HILL_ORC.0));
    let mut events = Vec::new();
    let orc = w.makemon(orc, Some(there(3, 3)), MmFlags::NONE, &mut events);
    let orc = orc.unwrap();
    assert_eq!(
        w.arena.items[loot].location,
        ItemLocation::CarriedBy(orc),
        "{:?}",
        w.carry.migrating_objs
    );
    assert_eq!(w.arena.items[loot].obj.oname, None);
    let name = w.arena.actors[orc].mon.mgivenname.clone().unwrap();
    assert!(name.ends_with(" of Gorbags"), "{name}");
    assert!(name.starts_with(char::is_uppercase), "{name}");
}

// C: dothrow.c throw_gold: what bhit left of the gold; zap.c:3904-3912
// hits_bars, one chance in five; mthrowu.c hit_bars, a coin says "Clink!"
#[test]
fn gold_flies_through_the_bars_or_rings() {
    let (mut rang, mut passed) = (0, 0);
    for seed in 0..40 {
        let mut w = room();
        reseed(&mut w, seed);
        w.player_gold = 10;
        w.level.set_tile(there(2, 0), Tile::IronBars);
        let throw = ActionAst::Gold(GoldUse::Throw {
            count: None,
            dir: Some(Direction::East),
        });
        let said = lines(&w.step_player_action(throw));
        let coins: Vec<_> = (w.arena.items.values())
            .filter(|i| i.class == nethacked_types::ItemClass::Coin)
            .collect();
        assert_eq!(coins.iter().map(|i| i.quantity).sum::<u32>(), 10);
        assert_eq!(w.player_gold, 0);
        let ItemLocation::Floor(lies) = coins[0].location else {
            panic!("{:?}", coins[0].location);
        };
        if has(&said, "Clink!") {
            assert_eq!(lies, there(1, 0), "seed {seed}: {said:?}");
            rang += 1;
        } else {
            assert!(lies.x > there(2, 0).x, "seed {seed}: {lies:?} {said:?}");
            passed += 1;
        }
    }
    assert!(rang > 0 && passed > 0, "{rang} rang, {passed} passed");
}
