//! Thrones and `#sit` (sit.c; `courtmon` of mkroom.c): the traces of C, and
//! what no trace reaches.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/turn.rs"]
mod turn;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ActorSex, CorpseSpecies};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, RoleId, WornMask};
use nethacked_sim::oracle::{self, replay_turns};
use nethacked_sim::question::PendingQuestion;
use nethacked_sim::sight::UTrapType;
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{BranchId, Buc, PolymorphForm, Tile, TrapType};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use walk::{at, drop_at, give, grant, room, set_trap, spawn, HERO};

/// The traces, "" or how many commands agree, a word of the difference, its
/// owner. "sit-trap" and "sit-bear" are in `m6a_gate1`.
const TRACES: [(&str, usize, &str, &str); 15] = [
    ("sit-corpse", 0, "", ""),
    ("sit-floor", 0, "", ""),
    ("sit-grave", 0, "", ""),
    ("sit-lava", 0, "", ""),
    ("sit-object", 0, "", ""),
    ("sit-sink", 0, "", ""),
    ("sit-water", 0, "", ""),
    ("grave-kick", 0, "", ""),
    ("throne-kick", 0, "", ""),
    ("throne-sit-2", 0, "", ""),
    ("throne-sit-3", 0, "", ""),
    ("throne-sit-4", 0, "", ""),
    ("sit-altar", 0, "pray.c", "M7: altar_wrath"),
    ("sit-egg", 0, "polyself", "M7: polyself"),
    ("throne-sit-1", 0, "Wiped out all newts.", "M7: do_genocide"),
];

#[test]
fn the_traces_of_thrones_and_sitting() {
    let mut bad = Vec::new();
    for (name, agreed, word, owner) in TRACES {
        let r = replay_turns(&oracle::load(name));
        let end = (r.difference.as_ref().map(|d| d.text.clone())).or(r.stopped.clone());
        let good = match (owner, &end) {
            ("", None) => r.agreed == r.played,
            ("", _) | (_, None) => false,
            _ if word.is_empty() => false,
            (_, Some(text)) => r.agreed == agreed && text.contains(word),
        };
        if !good {
            bad.push(format!("{name} ({owner}): {} agreed, {end:?}", r.agreed));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// `walk::room` with `tile` under a hero of 200 hit points.
fn on(tile: Tile) -> SimulationWorld {
    let mut w = room();
    turn::quiet(&mut w);
    w.moveloop.debug_mongen = false; // else makemon makes nobody
    w.level.set_tile(at(HERO.0, HERO.1), tile);
    let hero = w.player_id;
    let hero = &mut w.arena.actors[hero];
    (hero.hp, hero.max_hp) = (200, 200);
    w
}

fn with(mut w: SimulationWorld, change: impl FnOnce(&mut SimulationWorld)) -> SimulationWorld {
    change(&mut w);
    w
}

fn form(w: &mut SimulationWorld, species: M) {
    w.hero.base_hp = 200;
    w.hero.base_max_hp = 200;
    w.hero.polymorph = Some(PolymorphForm {
        monster_id: usize::from(species.0),
        hp: 200,
        max_hp: 200,
        duration: 500,
    });
}

fn sexed(w: &mut SimulationWorld, sex: ActorSex) {
    let hero = w.player_id;
    w.arena.actors[hero].sex = Some(sex);
}

fn sit(w: &mut SimulationWorld) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    let events = w.step_player_action(ActionAst::Sit);
    events.iter().filter_map(line).collect()
}

/// The first of the seeds with which sitting in the world `base` says `text`.
fn sought(base: &SimulationWorld, text: &str) -> (SimulationWorld, Vec<String>) {
    for seed in 0..1500 {
        let mut w = base.clone();
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        let said = sit(&mut w);
        if said.iter().any(|l| l.contains(text)) {
            return (w, said);
        }
    }
    panic!("nobody says {text:?}");
}

/// The first line of sitting, and whether it took a move.
fn first(mut w: SimulationWorld) -> (String, bool) {
    let before = w.scheduler.turn;
    let said = sit(&mut w);
    (
        said.first().cloned().unwrap_or_default(),
        w.scheduler.turn > before,
    )
}

const THRONE: Tile = Tile::Throne { looted: false };

fn throne(w: &SimulationWorld) -> bool {
    matches!(w.level.get_tile(at(HERO.0, HERO.1)), Tile::Throne { .. })
}

// C: sit.c throne_sit_effect
#[test]
fn the_effects_of_a_throne() {
    let mut base = on(THRONE);
    let hero = base.player_id;
    base.arena.actors[hero].hp = 100;
    let (w, _) = sought(&base, "You feel much, much better!");
    assert_eq!(w.arena.actors[hero].hp, 200);
    let hurt = |w: &SimulationWorld| 100 - w.arena.actors[hero].hp as i32;
    let massive = "A massive electric shock shoots through your body!";
    assert!((1..=30).contains(&hurt(&sought(&base, massive).0)));
    let safe = with(base.clone(), |w| grant(w, Prop::ShockRes));
    let (w, _) = sought(&safe, "An electric shock shoots through your body!");
    assert!((1..=6).contains(&hurt(&w)));
    let (w, said) = sought(&base, "\"Thine audience hath been summoned, ");
    let line = said.iter().position(|l| l.contains("audience")).unwrap();
    assert_eq!(said[line - 1], "A voice echoes:");
    assert!((2..=11).contains(&w.arena.actors.len()));
    let (w, _) = sought(&base, "Your mind turns into a pretzel!");
    assert!((15..=22).contains(&w.hero.afflictions.transient.confused));
    let (w, _) = sought(&base, "Your vision becomes clear.");
    let see = w.hero_props.get(Prop::SeeInvis).intrinsic;
    assert_eq!(see & FROMOUTSIDE, FROMOUTSIDE);
    sought(&w, "An image forms in your mind.");
    sought(&base, "You are granted an insight!");
    let prince = with(base, |w| form(w, M::ORCUS));
    sought(&prince, "You feel very comfortable here.");
}

// C: sit.c throne_sit_effect, cases 6, 9 and 11
#[test]
fn luck_decides_what_a_throne_does() {
    let mut base = on(THRONE);
    base.player_luck = 3;
    let (w, _) = sought(&base, "\"A curse upon thee for sitting upon this most holy");
    assert!((249..=350).contains(&w.hero.afflictions.transient.blinded));
    assert!((1..=2).contains(&w.player_luck));
    base.player_luck = -5;
    let (w, _) = sought(&base, "You feel your luck is changing.");
    assert_eq!(w.player_luck, -4);
    sought(&base, "You feel threatened.");
    let blind = with(on(THRONE), |w| grant(w, Prop::Blinded));
    sought(&blind, "Your eyes tingle...");
}

// C: sit.c throne_sit_effect, `!rn2(3)` after the effect
#[test]
fn a_throne_may_vanish_after_the_wish_and_the_teleport() {
    let base = on(THRONE);
    sought(&base, "The throne vanishes in a puff of logic.");
    let (mut gone, mut stays) = (0, 0);
    for seed in 0..1500 {
        let mut w = base.clone();
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        sit(&mut w);
        if !matches!(w.pending, Some(PendingQuestion::Wish(_))) {
            continue;
        }
        assert!(throne(&w), "it is asked before the throne vanishes");
        let wish = nethacked_core::Reply::Text("dagger".into());
        w.step_player_action(ActionAst::Answer(wish));
        assert!(w.pending.is_none());
        match throne(&w) {
            true => stays += 1,
            false => gone += 1,
        }
    }
    assert!(gone > 0 && stays > gone, "{gone} of {}", gone + stays);
    let away = (0..1500).any(|seed| {
        let mut w = base.clone();
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        let said = sit(&mut w);
        said.iter().any(|l| l.contains("wrenching")) && !throne(&w)
    });
    assert!(away, "it vanishes behind a hero it teleported");
}

// C: sit.c special_throne_effect
#[test]
fn the_throne_of_vlad() {
    let mut base = on(THRONE);
    base.current_branch = BranchId::VladsTower;
    let hero = base.player_id;
    let dagger = give(&mut base, hero, K::DAGGER);
    let (w, _) = sought(&base, "A greasy liquid sprays all over you!");
    assert!(w.arena.items[dagger].obj.greased);
    base.arena.items[dagger].buc = Buc::Cursed;
    sought(&base, "The throne somehow seems to be amused.");
    let (w, _) = sought(&base, "The throne seeems to be calling for help!");
    assert!(throne(&w));
    sought(&base, "This throne was not meant for those such as you!");
    let (w, _) = sought(&base, "The throne is covered in acid!");
    assert!((120..200).contains(&w.arena.actors[hero].hp));
    sought(
        &base,
        "As you sit on the throne, your body and mind start to",
    );
    sought(&base, "You feel extremely out of place.");
    let vampire = with(base.clone(), |w| form(w, M::VAMPIRE));
    sought(&vampire, "You feel unworthy.");
    let level = |w: &mut SimulationWorld| {
        w.arena.actors[hero].level = 5;
        w.progress.level_max = 5;
    };
    let strong = with(base.clone(), level);
    let (w, _) = sought(&strong, "Sitting on the throne was a terrible experience.");
    assert_eq!((w.arena.actors[hero].level, w.progress.level_max), (4, 4));
    let wished = (0..200).find_map(|seed| {
        let mut w = base.clone();
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        sit(&mut w);
        matches!(w.pending, Some(PendingQuestion::Wish(_))).then_some(w)
    });
    let mut w = wished.expect("four in thirteen");
    let wish = nethacked_core::Reply::Text("dagger".into());
    w.step_player_action(ActionAst::Answer(wish));
    assert!(!throne(&w), "it has spent its power");
}

// C: sit.c lay_an_egg
#[test]
fn who_lays_an_egg() {
    let bee = with(on(Tile::Room), |w| form(w, M::QUEEN_BEE));
    let mut kinds = Vec::new();
    for seed in 0..400 {
        let mut w = bee.clone();
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        sexed(&mut w, ActorSex::Female);
        w.player_nutrition = 900;
        assert_eq!(sit(&mut w)[0], "You lay an egg.");
        let egg = w.arena.items_at_floor(at(HERO.0, HERO.1))[0];
        let egg = &w.arena.items[egg];
        assert_eq!((egg.enchantment, egg.quantity), (1, 1));
        kinds.push(egg.obj.corpsenm.clone());
        assert!(w.player_nutrition <= 820);
    }
    let laid = |name: &str| {
        let is = |k: &&Option<CorpseSpecies>| **k == Some(CorpseSpecies::Vanilla(name.into()));
        kinds.iter().filter(is).count()
    };
    let (queens, workers) = (laid("QUEEN_BEE"), laid("KILLER_BEE"));
    assert_eq!(queens + workers, 400, "{:?}", kinds[0]);
    assert!((1..20).contains(&queens), "one in 77: {queens}");
    let male = with(bee.clone(), |w| {
        w.role_id = Some(RoleId::Archaeologist); // else a Valkyrie
        sexed(w, ActorSex::Male);
    });
    assert_eq!(first(male), ("Males can't lay eggs!".into(), false));
    let hungry = with(bee.clone(), |w| {
        sexed(w, ActorSex::Female);
        w.player_nutrition = 50;
    });
    let line = "You don't have enough energy to lay an egg.";
    assert_eq!(first(hungry), (line.into(), false));
    let eel = with(bee, |w| {
        sexed(w, ActorSex::Female);
        form(w, M::GIANT_EEL);
    });
    assert_eq!(first(eel), ("A splash tetra you are not.".into(), false));
}

// C: sit.c dosit, the hero who cannot
#[test]
fn a_hero_who_cannot_sit_loses_no_move() {
    let lev = with(on(Tile::Room), |w| grant(w, Prop::Levitation));
    assert_eq!(first(lev), ("You tumble in place.".into(), false));
    for (species, line) in [
        (M::HILL_ORC, "The hill orc won't offer "),
        (M::LICHEN, "The lichen has no lap."),
    ] {
        let mut w = on(Tile::Room);
        let holder = spawn(&mut w, species, at(HERO.0 + 1, HERO.1));
        w.plight.ustuck = Some(holder);
        let (said, took) = first(w);
        assert!(said.starts_with(line) && !took, "{said}");
    }
}

// C: sit.c dosit, objects and traps
#[test]
fn sitting_on_objects_and_in_traps() {
    let lying = |kind| {
        with(on(Tile::Room), |w| {
            drop_at(w, at(HERO.0, HERO.1), kind);
        })
    };
    let said = sit(&mut lying(K::DAGGER));
    assert_eq!(
        said[..2],
        ["You sit on the dagger.", "It's not very comfortable..."]
    );
    assert_eq!(sit(&mut lying(K::LARGE_BOX)), ["You sit on the large box."]);
    let snake = with(lying(K::DAGGER), |w| form(w, M::SNAKE));
    assert_eq!(first(snake).0, "You coil up around the dagger.");
    let dragon = with(lying(K::GOLD_PIECE), |w| form(w, M::RED_DRAGON));
    assert_eq!(first(dragon).0, "You coil up around your meager hoard.");
    let held = |trap, kind| {
        with(on(Tile::Room), |w| {
            set_trap(w, at(HERO.0, HERO.1), trap);
            (w.plight.utrap, w.plight.utraptype) = (30, kind);
        })
    };
    let mut w = held(TrapType::Web, UTrapType::Web);
    assert_eq!(
        sit(&mut w)[0],
        "You sit in the spider web and get entangled further!"
    );
    assert!((35..=44).contains(&w.plight.utrap));
    let mut w = held(TrapType::SpikedPit, UTrapType::Pit);
    assert_eq!(sit(&mut w)[0], "You sit down on a spike.  Ouch!");
    assert_eq!(w.arena.actors[w.player_id].hp, 199);
    assert_eq!(
        first(held(TrapType::Pit, UTrapType::Pit)).0,
        "You sit down in the pit."
    );
    let floor = with(on(Tile::Room), |w| {
        (w.plight.utrap, w.plight.utraptype) = (5, UTrapType::InFloor);
    });
    assert_eq!(first(floor).0, "You can't maneuver to sit!");
}

// C: sit.c dosit, the terrain
#[test]
fn sitting_on_the_terrain() {
    let mut ice = on(Tile::Ice { was_moat: false });
    ice.hero_props.get_mut(Prop::ColdRes).intrinsic = 0; // a Valkyrie's own
    let said = sit(&mut ice.clone());
    assert_eq!(said[..2], ["You sit on the ice.", "The ice feels cold."]);
    let warm = with(ice, |w| grant(w, Prop::ColdRes));
    assert_eq!(sit(&mut warm.clone()), ["You sit on the ice."]);
    let stairs = on(Tile::Stairs { up: true });
    assert_eq!(first(stairs).0, "You sit on the stairs.");
    let mut pool = with(on(Tile::Pool), |w| grant(w, Prop::Wwalking));
    let hero = pool.player_id;
    let mail = give(&mut pool, hero, K::PLATE_MAIL);
    pool.setworn(Some(mail), WornMask::W_ARM);
    let rusty = (0..60).any(|seed| {
        let mut w = pool.clone();
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        assert_eq!(sit(&mut w)[0], "You sit in the water.");
        w.arena.items[mail].erosion > 0
    });
    assert!(rusty, "one in ten");
}

// C: mkroom.c courtmon
#[test]
fn a_deep_court_is_stronger() {
    let court = |depth| {
        let base = with(on(THRONE), |w| w.depth = depth);
        let mut glyphs = std::collections::BTreeSet::new();
        for seed in 0..600 {
            let mut w = base.clone();
            w.rng = ChaCha8Rng::seed_from_u64(seed);
            if sit(&mut w).iter().any(|l| l.contains("audience")) {
                let others = w.arena.actors.iter().filter(|(id, _)| *id != w.player_id);
                glyphs.extend(
                    others.filter_map(|(_, a)| Some(w.ruleset.monster_for_actor(a)?.glyph)),
                );
            }
        }
        glyphs
    };
    let shallow = court(1);
    assert!(
        shallow.contains(&'k') && shallow.contains(&'G'),
        "{shallow:?}"
    );
    assert!(!shallow.contains(&'T') && !shallow.contains(&'D'));
    assert!(court(40).contains(&'T'));
}
