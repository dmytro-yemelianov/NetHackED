//! M6a D1: the hero digs with a pick or an axe (dig.c), against C's traces
//! and, for the lines no trace reaches, against C's own code and texts.

use nethacked_arena::{ItemId, ItemLocation, ObjState};
use nethacked_core::{ActionAst, Reply};
use nethacked_data::{
    create_item_record, ItemKindId as K, MonsterSpeciesId as M, Prop, RaceId, RoleId,
};
use nethacked_sim::oracle::{self, replay_turns};
use nethacked_sim::question::PendingQuestion;
use nethacked_sim::sight::UTrapType;
use nethacked_sim::{Buc, GameEvent, ObjectTimerKind, ObjectTimerTarget, SimulationWorld};
use nethacked_types::{BranchId, Coord, DoorState, Tile, TrapType};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

#[path = "support/bill.rs"]
#[allow(dead_code)]
mod bill;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/made.rs"]
mod support_made;
#[path = "support/walk.rs"]
mod walk;

use walk::{at, drop_at, grant, room, set_trap, spawn, HERO};

const WALL: Tile = Tile::VWALL;
const TREE: Tile = Tile::Tree {
    looted: false,
    swarm: false,
};

fn east() -> Coord {
    at(HERO.0 + 1, HERO.1)
}

fn here() -> Coord {
    at(HERO.0, HERO.1)
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let text = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(text).collect()
}

/// The hero of [`room`] wields a new tool.
fn digger(kind: K) -> (SimulationWorld, ItemId) {
    let mut w = room();
    let by = ItemLocation::CarriedBy(w.player_id);
    let tool = create_item_record(kind, by, Buc::Uncursed);
    let tool = w.arena.spawn_item(tool);
    w.set_uwep(Some(tool));
    (w, tool)
}

/// She applies the tool she wields and answers `key` to the question where to dig.
fn apply(w: &mut SimulationWorld, key: &str) -> Vec<String> {
    let pack = w.arena.items_carried_by(w.player_id);
    let tool = pack.iter().position(|i| Some(*i) == w.uwep()).unwrap();
    w.step_player_action(ActionAst::Apply(tool));
    let asked = matches!(w.pending, Some(PendingQuestion::Direction(_)));
    assert!(asked, "{:?}", w.pending);
    lines(&w.step_player_action(ActionAst::Answer(Reply::Text(key.into()))))
}

/// She digs down, again when something stops her, until C says `text`.
fn apply_until(w: &mut SimulationWorld, text: &str) -> Vec<String> {
    let mut said = Vec::new();
    let hero = w.player_id;
    for _ in 0..9 {
        w.arena.actors.retain(|id, _| id == hero); // who was generated
        said.extend(apply(w, ">"));
        if has(&said, text) {
            return said;
        }
    }
    panic!("{text}: {said:?}");
}

/// The same with `tile` east of her.
fn at_the_east(kind: K, tile: Tile) -> (SimulationWorld, Vec<String>) {
    let (mut w, _) = digger(kind);
    w.level.set_tile(east(), tile);
    let said = apply(&mut w, "l");
    (w, said)
}

fn has(said: &[String], text: &str) -> bool {
    said.iter().any(|t| t == text)
}

/// The traces C and Rust agree on to the end.
const TRACES: [&str; 29] = [
    "dig-down",
    "dig-rock",
    "dig-wall",
    "dig-door",
    "dig-boulder",
    "dig-tree",
    "dig-stairs",
    "dig-throne",
    "dig-grave",
    "dig-interrupt",
    "dig-adj-pit",
    "dig-flood",
    "dig-fountain",
    "rb-bars",
    "bars-throw",
    "rb-landmine",
    "scatter-landmine-mon",
    "push-boulder",
    "push-door",
    "push-hole",
    "push-landmine",
    "push-monster",
    "push-object",
    "push-pit",
    "push-rolling-boulder",
    "push-spiked-pit",
    "push-trapdoor",
    "push-wall",
    "push-web",
];

const ZAP: &str = "the hero's own zap: exercise and dobuzz of a wand (M7)";
const VAPORS: &str = "the vapors of the broken potion, potionbreathe (M7)";
const KICK: &str = "dokick, the hero's kick (M7)";
const CHEW: &str = "still_chewing of a hero in another form (M7)";

/// The other traces: exactly the commands that agree, a word of what ends the
/// replay there, and who owns it.
const STOPS: [(&str, usize, &str, &str); 4] = [
    ("scatter-landmine", 0, "at exercise attrib.c:509", VAPORS),
    ("bars-chew", 0, "You start chewing on a bar.", CHEW),
    ("bars-walk", 2, "at exercise attrib.c:509", KICK),
    ("bars-zap", 0, "at exercise attrib.c:509", ZAP),
];

// C: dig.c use_pick_axe, use_pick_axe2, dig, dighole, digactualhole; mthrowu.c
// hits_bars, hit_bars; hack.c moverock; explode.c scatter
#[test]
fn the_traces_of_the_card() {
    let mut bad = Vec::new();
    let whole = TRACES.iter().map(|n| (*n, None));
    let stops = STOPS.iter().map(|s| (s.0, Some(s)));
    for (name, stop) in whole.chain(stops) {
        let r = replay_turns(&oracle::load(name));
        let end = (r.difference.as_ref().map(|d| d.text.clone())).or(r.stopped.clone());
        let good = match (stop, &end) {
            (None, None) => r.agreed == r.played,
            (Some(s), Some(text)) => r.agreed == s.1 && text.contains(s.2),
            _ => false,
        };
        if !good {
            let owner = stop.map_or("", |s| s.3);
            bad.push(format!("{name} ({owner}): {} agreed, {end:?}", r.agreed));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The traces do not tell what lies under the floor: the objects of the
/// scenario (scripts/oracle/scenarios/buried-dig.lua) with the ids C gave them.
// C: dig.c unearth_objs, digactualhole (:739 "something unearthed")
#[test]
fn the_traces_of_what_is_buried() {
    for (name, first, rots) in [("buried-dig", 80, 242), ("buried-wait", 43, 247)] {
        let report = oracle::replay_turns_from(&oracle::load(name), |w| {
            let kinds = [K::POT_HEALING, K::CORPSE, K::DAGGER];
            for (n, kind) in kinds.into_iter().enumerate() {
                let c = at(10 + n / 2, 5);
                let mut item = create_item_record(kind, ItemLocation::Buried(c), Buc::Uncursed);
                item.obj = ObjState {
                    o_id: first + n as u32,
                    age: 1,
                    dknown: false,
                    bknown: false,
                    rknown: false,
                    cknown: false,
                    lknown: false,
                    ..Default::default()
                };
                if kind == K::CORPSE {
                    let rules = w.ruleset.clone();
                    rules.set_corpse_species(&mut item, &rules.monsters[M::NEWT.0 as usize]);
                }
                let item = w.arena.spawn_item(item);
                w.arena.items[item].weight = [20, 10, 10][n];
                if kind == K::CORPSE {
                    let corpse = ObjectTimerTarget::Active(item);
                    let _ = w.start_object_timer(corpse, ObjectTimerKind::RotCorpse, rots - 1);
                }
            }
        });
        let end = (&report.difference, &report.stopped);
        assert!(matches!(end, (None, None)), "{name}: {end:?}");
        assert_eq!(report.agreed, report.played, "{name}");
    }
}

// C: dig.c:476 a wall's doorway, :514-526 its line
#[test]
fn a_wall_becomes_what_the_level_makes_of_it() {
    for (maze, cave, dug) in [
        (true, false, Tile::Room),
        (false, true, Tile::Corr),
        (false, false, DOORWAY),
    ] {
        let (mut w, _) = digger(K::PICK_AXE);
        w.level.set_tile(east(), WALL);
        if maze {
            support_made::stand_on(&mut w, BranchId::Gehennom, 1);
            w.level.flags.is_maze_lev = true;
        }
        w.level.flags.is_cavernous_lev = cave;
        let said = apply(&mut w, "l");
        assert!(has(&said, "You start digging."), "{said:?}");
        assert!(has(&said, "You hit the rock with all your might."));
        assert!(has(&said, "You make an opening in the wall."));
        assert_eq!(*w.level.get_tile(east()), dug);
        assert_eq!(w.carry.digging.level, (0, -1), "cleanup");
    }
}

const DOORWAY: Tile = Tile::Door {
    state: DoorState::NoDoor,
    trapped: false,
};

// C: dig.c:325-334, W_NONDIGGABLE (the test sets the flag)
#[test]
fn a_wall_or_a_tree_that_nobody_digs() {
    for (tool, tile, line) in [
        (K::PICK_AXE, WALL, "This wall is too hard to dig into."),
        (K::AXE, TREE, "This tree seems to be petrified."),
    ] {
        let (mut w, _) = digger(tool);
        w.level.set_tile(east(), tile.clone());
        w.level.sq.entry(east()).or_default().nondiggable = true;
        let said = apply(&mut w, "l");
        assert!(has(&said, line), "{said:?}");
        assert_eq!(*w.level.get_tile(east()), tile);
        assert_eq!(w.carry.digging.effort, 0);
        assert_eq!(w.occupation(), None);
    }
}

// C: dig.c:481-494 a secret door, :506 a trapped door explodes
#[test]
fn a_secret_door_breaks_and_a_trapped_one_explodes() {
    let secret = |trapped| Tile::SecretDoor {
        locked: true,
        trapped,
    };
    let (w, said) = at_the_east(K::PICK_AXE, secret(false));
    assert!(has(&said, "You break through a secret door!"), "{said:?}");
    let broken = Tile::Door {
        state: DoorState::Broken,
        trapped: false,
    };
    assert_eq!(*w.level.get_tile(east()), broken);
    let (w, said) = at_the_east(K::PICK_AXE, secret(true));
    assert!(has(&said, "KABOOM!!  The door was booby-trapped!"));
    assert_eq!(*w.level.get_tile(east()), DOORWAY);
}

// C: dig.c:1227-1295, what the tool does to a square it does not dig
#[test]
fn a_swing_at_what_the_tool_does_not_dig() {
    for (tool, tile, line) in [
        (K::PICK_AXE, Tile::IronBars, "Clang!"),
        (K::PICK_AXE, Tile::Water, "Splash!"),
        (K::PICK_AXE, Tile::LavaWall, "Splash!"),
        (K::PICK_AXE, TREE, "You need an axe to cut down a tree."),
        (K::AXE, WALL, "You need a pick to dig rock."),
        (
            K::PICK_AXE,
            Tile::Room,
            "You swing your pick-axe through thin air.",
        ),
    ] {
        let (w, said) = at_the_east(tool, tile.clone());
        assert!(has(&said, line), "{line}: {said:?}");
        assert_eq!(*w.level.get_tile(east()), tile);
        assert_eq!(w.occupation(), None);
    }
}

// C: dig.c:1254-1270 the axe on a hard object
#[test]
fn an_axe_only_strikes_sparks_from_a_boulder() {
    let (mut w, _) = digger(K::AXE);
    drop_at(&mut w, east(), K::BOULDER);
    let said = apply(&mut w, "l");
    let sparks = "Sparks fly as you whack the boulder.";
    assert!(said.iter().any(|t| t.starts_with(sparks)), "{said:?}");
}

// C: dig.c:1232-1243 nomul(-d(2, 2)), "You pull free."
#[test]
fn a_web_holds_the_tool_and_the_hero() {
    let (mut w, _) = digger(K::PICK_AXE);
    set_trap(&mut w, east(), TrapType::Web);
    let said = apply(&mut w, "l");
    assert!(has(&said, "There is a spider web there!"), "{said:?}");
    assert!(has(&said, "Your pick-axe becomes entangled in the web."));
    assert!(w.level.traps[&east()].tseen);
}

// C: dig.c:1176-1200, :1335 the ways up, to herself and off the floor
#[test]
fn a_dig_at_no_square() {
    let (mut w, _) = digger(K::PICK_AXE);
    let hp = w.arena.actors[w.player_id].hp;
    let said = apply(&mut w, "<");
    assert!(has(&said, "You can't reach the ceiling."), "{said:?}");
    let said = apply(&mut w, ".");
    assert!(has(&said, "You hit yourself with your pick-axe."));
    assert!(w.arena.actors[w.player_id].hp < hp);
    grant(&mut w, Prop::Levitation);
    assert!(has(&apply(&mut w, "<"), "You don't have enough leverage."));
    assert!(has(&apply(&mut w, ">"), "You can't reach the floor."));
}

// C: dig.c:1343-1352 an axe downward; :1108-1133 the verb and the choices
#[test]
fn an_axe_scratches_the_floor() {
    let (mut w, _) = digger(K::AXE);
    w.level.set_tile(east(), TREE);
    w.step_player_action(ActionAst::Apply(0));
    let Some(PendingQuestion::Direction(q)) = &w.pending else {
        panic!("no question");
    };
    assert_eq!(q.prompt, "In what direction do you want to chop? [l>]");
    w.step_player_action(ActionAst::Answer(Reply::Quit));
    let said = apply(&mut w, ">");
    assert!(has(&said, "Your axe merely scratches the floor."));
    assert!(w.level.traps.is_empty());
}

// C: dig.c:214-250, 262-295 where nobody digs down
#[test]
fn the_places_that_refuse_a_pit() {
    let altar = Tile::altar(nethacked_types::Alignment::Neutral);
    let (mut w, _) = digger(K::PICK_AXE);
    w.level.set_tile(here(), altar);
    let said = apply(&mut w, ">");
    assert!(has(&said, "The altar is too hard to break apart."));

    let (mut w, _) = digger(K::PICK_AXE);
    drop_at(&mut w, here(), K::BOULDER);
    let said = apply(&mut w, ">");
    assert!(has(&said, "There isn't enough room to dig in here."));

    let (mut w, _) = digger(K::PICK_AXE);
    set_trap(&mut w, here(), TrapType::MagicPortal);
    let said = apply(&mut w, ">");
    assert!(has(&said, "The floor here is too hard to dig in."));
    assert_eq!(w.level.traps[&here()].trap_type, TrapType::MagicPortal);
}

// C: dig.c dig :384-387, digactualhole :800-827: her own hole takes her down
// at once, to C's dlevel + 1, in Sokoban, a branch that climbs, too
#[test]
fn a_hole_drops_her_one_level() {
    for (branch, depth, to) in [(BranchId::DungeonsOfDoom, 2, 3), (BranchId::Sokoban, 2, 3)] {
        let (mut w, _) = digger(K::PICK_AXE);
        support_made::stand_on(&mut w, branch, depth);
        let said = apply_until(&mut w, "You dig a pit in the floor.");
        assert!(has(&said, "You start digging downward."), "{said:?}");
        assert_eq!(w.level.traps[&here()].trap_type, TrapType::Pit);
        assert!(w.level.traps[&here()].madeby_u);
        assert_eq!(w.depth, depth, "a pit first");
        let said = apply_until(&mut w, "You dig a hole through the floor.");
        assert!(has(&said, "You fall through..."));
        assert_eq!((w.current_branch, w.depth), (branch, to));
        assert_eq!(w.carry.digging, Default::default());
    }
}

// C: dungeon.c Can_dig_down; dig.c:232-241 DIGCHECK_PASSED_PITONLY
#[test]
fn sokoban_has_pits_only() {
    let (mut w, _) = digger(K::PICK_AXE);
    (w.current_branch, w.depth) = (BranchId::Sokoban, 5);
    w.level.flags.hardfloor = true;
    apply(&mut w, ">");
    assert_eq!(w.level.traps[&here()].trap_type, TrapType::Pit);
}

// C: dig.c:601-634 fillholetyp, :966-982 the hole fills
#[test]
fn a_pit_beside_a_moat_fills() {
    let (mut w, _) = digger(K::PICK_AXE);
    for x in HERO.0 - 1..=HERO.0 + 1 {
        for y in [HERO.1 - 1, HERO.1 + 1] {
            w.level.set_tile(at(x, y), Tile::Moat);
        }
    }
    let said = apply(&mut w, ">");
    // rn2(7) of six moats: 0 alone leaves it dry
    assert!(
        has(&said, "As you dig, the hole fills with water!"),
        "{said:?}"
    );
    assert_eq!(*w.level.get_tile(here()), Tile::Moat);
    assert!(w.level.traps.is_empty());
}

// C: dig.c:1046-1055 the alignment, :1078 an empty grave's square
#[test]
fn a_grave_robber_is_despicable() {
    for (role, line) in [
        (
            RoleId::Archaeologist,
            "You feel like a despicable grave-robber!",
        ),
        (
            RoleId::Knight,
            "You have violated the sanctity of this grave!",
        ),
    ] {
        let (mut w, _) = digger(K::PICK_AXE);
        w.role_id = Some(role);
        w.arena.actors[w.player_id].alignment = nethacked_types::Alignment::Lawful;
        let grave = Tile::Grave {
            disturbed: false,
            empty: false,
        };
        w.level.set_tile(here(), grave);
        let said = apply(&mut w, ">");
        assert!(has(&said, line), "{said:?}");
        assert_eq!(*w.level.get_tile(here()), Tile::Room);
    }
}

// C: dig.c:315 the effort stays for the next command; context.digging is saved
#[test]
fn a_half_dug_wall_is_saved() {
    let (mut w, _) = digger(K::PICK_AXE);
    w.level.set_tile(east(), WALL);
    w.carry.digging.effort = 60;
    w.carry.digging.pos = Some(east());
    w.carry.digging.level = (w.current_branch as i16, w.depth as i16);
    let save = serde_json::to_string(&w).unwrap();
    let mut back: SimulationWorld = serde_json::from_str(&save).unwrap();
    assert_eq!(back.carry.digging, w.carry.digging);
    let (turn, said) = (back.scheduler.turn, apply(&mut back, "l"));
    assert!(has(&said, "You continue digging."), "{said:?}");
    assert_eq!(*back.level.get_tile(east()), DOORWAY);
    // at least 10 a turn from 60: at most five turns to pass 100
    assert!(back.scheduler.turn - turn <= 6);
}

// C: dig.c:559, :428 a shop's wall resists before it gives way, and is billed
#[test]
fn a_shops_door_resists() {
    let (mut w, _) = digger(K::PICK_AXE);
    let shk = bill::shopkeeper(&mut w, at(HERO.0 - 1, HERO.1));
    bill::in_shop(&mut w, shk);
    let door = Tile::Door {
        state: DoorState::Closed,
        trapped: false,
    };
    w.level.set_tile(east(), door.clone());
    let said = apply(&mut w, "l");
    assert!(has(&said, "This door seems too hard to dig into."));
    assert_eq!(*w.level.get_tile(east()), door);
}

// C: hack.c:2271 domove_fight_empty: F with a wielded pick digs
#[test]
fn a_fight_with_a_wall_digs() {
    let (mut w, _) = digger(K::PICK_AXE);
    w.level.set_tile(east(), WALL);
    let said = lines(&w.step_player_action(ActionAst::MeleeAttack(east())));
    assert!(has(&said, "You start digging."), "{said:?}");
    assert_eq!(*w.level.get_tile(east()), DOORWAY);
}

// C: dig.c mdig_tunnel, the tree and the secret corridor
#[test]
fn a_dwarf_digs_a_tree_and_a_secret_corridor() {
    for (tile, dug) in [(TREE, Tile::Room), (Tile::SecretCorr, Tile::Corr)] {
        let (mut w, _) = digger(K::PICK_AXE);
        let c = at(HERO.0 + 3, HERO.1);
        let dwarf = spawn(&mut w, M::DWARF, c);
        w.level.set_tile(c, tile);
        assert!(!w.mdig_tunnel(dwarf, &mut Vec::new()));
        assert_eq!(*w.level.get_tile(c), dug);
    }
}

// C: dig.c:388, :1186, :1262 the killers of a hero who digs
#[test]
fn the_killers_of_a_digger_have_ukrainian_names() {
    use nethacked_i18n::{Locale, Messages};
    for name in ["her own pick-axe", "chopping off his own foot"] {
        assert_ne!(Messages::killer_name(name, Locale::Uk), name);
    }
}

/// What the hero of `set` says when she digs toward `key`, over many seeds.
fn over_seeds(key: &str, set: impl Fn(&mut SimulationWorld)) -> Vec<String> {
    let mut said = Vec::new();
    for seed in 0..60 {
        let (mut w, _) = digger(K::PICK_AXE);
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        set(&mut w);
        said.extend(apply(&mut w, key));
    }
    said
}

/// A dig she started before: `effort` spent on `c`.
fn dug_before(w: &mut SimulationWorld, c: Coord, effort: i32) {
    let digging = &mut w.carry.digging;
    (digging.pos, digging.down, digging.effort) = (Some(c), c == here(), effort);
    digging.level = (w.current_branch as i16, w.depth as i16);
}

// C: dig.c:336-363 a Fumbling hero
#[test]
fn a_fumbling_hero_drops_bangs_or_misses() {
    let said = over_seeds("l", |w| {
        w.level.set_tile(east(), WALL);
        grant(w, Prop::Fumbling);
    });
    for line in [
        "You fumble and drop your pick-axe.",
        "Bang!  You hit with the broad side of the pick-axe!",
        "Your swing misses its mark.",
    ] {
        assert!(has(&said, line), "{line}");
    }
}

// C: dig.c:368 the effort of a dwarf is doubled: 60 and at least 10 pass 100
// in one turn, before the line of an unfinished dig
#[test]
fn a_dwarf_digs_twice_as_fast() {
    for (race, unfinished) in [(RaceId::Dwarf, false), (RaceId::Human, true)] {
        let (mut w, _) = digger(K::PICK_AXE);
        w.hero_race = race;
        w.level.set_tile(east(), WALL);
        dug_before(&mut w, east(), 60);
        let said = apply(&mut w, "l");
        let might = has(&said, "You hit the rock with all your might.");
        assert_eq!(might, unfinished, "{race:?}: {said:?}");
    }
}

// C: dig.c:397-417 in the bear trap that holds her
#[test]
fn a_dig_in_a_bear_trap_frees_her_or_hits_her_foot() {
    let said = over_seeds(">", |w| {
        set_trap(w, here(), TrapType::BearTrap);
        (w.plight.utrap, w.plight.utraptype) = (5, UTrapType::BearTrap);
        dug_before(w, here(), 49);
    });
    assert!(has(&said, "You destroy the bear trap with your pick-axe."));
    assert!(has(&said, "You hit yourself in the foot."));
}

// C: dig.c:418-430 where only a pit may be dug, a trap goes first
#[test]
fn a_trap_on_a_hard_floor_is_destroyed() {
    let (mut w, _) = digger(K::PICK_AXE);
    w.level.flags.hardfloor = true;
    set_trap(&mut w, here(), TrapType::SleepingGas);
    dug_before(&mut w, here(), 49);
    let said = apply(&mut w, ">");
    let line = "You destroy a sleeping gas trap with your pick-axe.";
    assert!(has(&said, line), "{said:?}");
    assert!(w.level.traps.is_empty());
    assert_eq!(w.carry.digging.effort, 0);
}

// C: dig.c:1350-1352 shopdig(0), :806 shopdig(1): who owes loses her pack
#[test]
fn the_keeper_warns_and_then_grabs_the_pack() {
    let (mut w, pick) = digger(K::PICK_AXE);
    let shk = bill::shopkeeper(&mut w, at(HERO.0 - 1, HERO.1));
    bill::in_shop(&mut w, shk);
    let (dnum, dlevel) = (w.current_branch as i16, w.depth as i16);
    let eshk = w.arena.actors[shk].mon.eshk.as_mut().unwrap();
    (eshk.shoplevel.dnum, eshk.shoplevel.dlevel) = (dnum, dlevel);
    eshk.debit = 100;
    let hero = w.player_id;
    walk::give(&mut w, hero, K::DAGGER);
    let mut said = Vec::new();
    for _ in 0..9 {
        said.extend(apply(&mut w, ">"));
        if has(&said, "You fall through...") {
            break;
        }
    }
    let warned = |t: &String| t.contains("do not damage the floor here!");
    assert!(said.iter().any(warned), "{said:?}");
    let fall = said.iter().position(|t| t == "You fall through...");
    let grab = said.iter().position(|t| t.contains("your backpack!"));
    assert!(grab.is_some() && grab < fall, "{said:?}");
    // what she wields stays
    assert_eq!(w.arena.items_carried_by(hero), [pick]);
}

// C: dig.c:347-354 a cursed pick is welded to her hands
#[test]
fn a_welded_pick_bounces() {
    let said = over_seeds("l", |w| {
        w.level.set_tile(east(), WALL);
        grant(w, Prop::Fumbling);
        let pick = w.uwep().unwrap();
        w.arena.items[pick].buc = Buc::Cursed;
    });
    let ouch = "Ouch!  Your pick-axe bounces and hits you!";
    assert!(has(&said, ouch));
    assert!(!has(&said, "You fumble and drop your pick-axe."));
}

// C: dig.c:1174 Underwater; :273 a ladder
#[test]
fn water_and_a_ladder_resist() {
    let (mut w, _) = digger(K::PICK_AXE);
    w.level.set_tile(here(), Tile::Ladder { up: false });
    let said = apply(&mut w, ">");
    assert!(has(&said, "The ladder resists your effort."), "{said:?}");
    w.plight.uinwater = true;
    let said = apply(&mut w, "l");
    let line = "Turbulence torpedoes your digging attempts.";
    assert!(has(&said, line), "{said:?}");
}

// C: dig.c:919-925 a magical trap explodes under the pick
#[test]
fn a_magic_trap_explodes() {
    let (mut w, _) = digger(K::PICK_AXE);
    let hero = w.player_id;
    (w.arena.actors[hero].hp, w.arena.actors[hero].max_hp) = (200, 200);
    set_trap(&mut w, here(), TrapType::Magic);
    dug_before(&mut w, here(), 49);
    apply(&mut w, ">");
    assert!(w.level.traps.is_empty());
    // 20 + d(3, 6)
    assert!((23..=38).contains(&(200 - w.arena.actors[hero].hp)));
}

// C: dig.c:1049 a Samurai, :1066-1071 hallucination and blindness
#[test]
fn a_grave_opened_by_a_samurai_who_sees_things() {
    let grave = |w: &mut SimulationWorld| {
        let (disturbed, empty) = (false, false);
        w.level.set_tile(here(), Tile::Grave { disturbed, empty });
        dug_before(w, here(), 49);
        w.role_name = "Samurai".into();
    };
    let owners = [
        "Dude!  The living dead!",
        "I want my mummy!",
        "The grave's owner is very upset!",
        "You've disturbed a tomb!",
    ];
    let said = over_seeds(">", |w| {
        grave(w);
        w.hero.afflictions.transient.hallucinating = 500;
    });
    assert!(has(&said, "You disturb the honorable dead!"));
    assert_eq!(owners.map(|o| has(&said, o)), [true, true, false, false]);
    let said = over_seeds(">", |w| {
        grave(w);
        grant(w, Prop::Blinded);
    });
    assert_eq!(owners.map(|o| has(&said, o)), [false; 4]);
}

/// The bars east of her, and what she strikes them with.
fn strike(
    kind: K,
    change: impl Fn(&mut SimulationWorld, ItemId),
) -> (SimulationWorld, Vec<String>) {
    let (mut w, wep) = digger(kind);
    w.level.set_tile(east(), Tile::IronBars);
    change(&mut w, wep);
    let said = lines(&w.step_player_action(ActionAst::MeleeAttack(east())));
    (w, said)
}

// C: mthrowu.c hit_bars, barsounds; hack.c domove_fight_ironbars
#[test]
fn the_bars_ring_by_what_strikes_them() {
    for (kind, sound) in [
        (K::HEAVY_IRON_BALL, "Whang!"),
        (K::PANCAKE, "Whap!"),
        (K::LEATHER_ARMOR, "Flapp!"),
        (K::SILVER_SABER, "Clink!"),
        (K::MACE, "Clonk!"),
    ] {
        let (_, said) = strike(kind, |_, _| {});
        assert!(has(&said, sound), "{kind:?}: {said:?}");
    }
}

// C: mthrowu.c hit_bars, POT_ACID; monmove.c dissolve_bars
#[test]
fn acid_dissolves_the_bars_that_may_be_dug() {
    let (w, said) = strike(K::POT_ACID, |_, _| {});
    assert!(has(&said, "The iron bars are dissolved!"), "{said:?}");
    assert_eq!(*w.level.get_tile(east()), Tile::Corr, "outside of a room");
    assert_eq!(w.uwep(), None);
    let (w, said) = strike(K::POT_ACID, |w, _| {
        w.level.sq.entry(east()).or_default().nondiggable = true;
    });
    assert!(has(&said, "You hear a hissing noise."), "{said:?}");
    assert_eq!(*w.level.get_tile(east()), Tile::IronBars);
}

// C: mthrowu.c hit_bars, max(2, 40 - acurrstr() - spe)
#[test]
fn a_heavy_hammer_breaks_the_bars() {
    let (mut w, wep) = digger(K::WAR_HAMMER);
    w.arena.items[wep].enchantment = 100;
    for _ in 0..60 {
        w.level.set_tile(east(), Tile::IronBars);
        let said = lines(&w.step_player_action(ActionAst::MeleeAttack(east())));
        if has(&said, "You break the bars apart!") {
            assert_eq!(*w.level.get_tile(east()), Tile::Corr);
            return;
        }
    }
    panic!("one chance in two never came");
}
