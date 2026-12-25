//! Replays the C traces of experience levels: `#levelchange` up to 14 and
//! back (C: wizcmds.c wiz_level_change; exper.c pluslvl, losexp, newpw;
//! attrib.c newhp, adjabil), the three potions of gain level (potion.c
//! peffect_gain_level) and a wraith corpse (eat.c cpostfx); then starting HP
//! and Pw (u_init.c), ranged kills and the level intrinsics (adjabil).

use nethacked_arena::{CorpseSpecies, ItemLocation, ItemRecord};
use nethacked_data::props::intrinsic::{FROMEXPER, FROMOUTSIDE};
use nethacked_data::Prop;
use nethacked_dungeon::level::DungeonLevel;
use nethacked_dungeon::room::{DestArea, Rect, Room, RoomType};
use nethacked_sim::oracle::{self, Draw, Trace};
use nethacked_sim::StoredLevel;
use nethacked_sim::{ActionAst, Buc, CharacterConfig, Coord, GameEvent, ItemClass};
use nethacked_sim::{Direction, Gender, MonsterSpeciesId, RaceId, RoleId, SimulationWorld, Tile};
use nethacked_types::{Alignment, BranchId, Locale};

const HERE: Coord = Coord::new_unchecked(10, 5);

/// C's draws without `eatcorpse`'s (eat.c), which Rust does not make yet.
fn own_draws(t: &Trace) -> Vec<Draw> {
    let own = |d: &Draw| d.file() != "eat.c";
    oracle::draws(t).into_iter().filter(own).collect()
}

/// The trace's hero alone at (10,5) on a lit floor, her state from the header.
fn world(t: &Trace) -> SimulationWorld {
    let role = match t.header["role"].as_str() {
        "Wizard" => RoleId::Wizard,
        _ => RoleId::Valkyrie,
    };
    let gender = match t.header["gender"].as_str() {
        "male" => Gender::Male,
        _ => Gender::Female,
    };
    let config = CharacterConfig {
        name: "wizard".into(),
        role,
        race: RaceId::Human,
        gender,
        alignment: Alignment::Neutral,
        pettype: nethacked_data::PetType::None, // she is alone
    };
    let mut w = SimulationWorld::new_with_character(1, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.level.set_tile(HERE, Tile::Room);
    w.arena.actors.get_mut(pid).unwrap().coord = HERE;
    oracle::hero_from_header(&mut w, t);
    w
}

fn carry(w: &mut SimulationWorld, name: &str, class: ItemClass, buc: Buc) -> usize {
    let pid = w.player_id;
    let id = w.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: name.into(),
        class,
        weight: 20,
        buc,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(pid),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 0,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });
    let idx = w.arena.items_carried_by(pid).iter().position(|&i| i == id);
    idx.expect("carried")
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// HP, Pw, level, experience and depth against the trace's end state.
fn check_end(name: &str, w: &SimulationWorld, t: &Trace) {
    let p = &w.arena.actors[w.player_id];
    let got = [
        ("hp", p.hp as u64),
        ("hpmax", p.max_hp as u64),
        ("pw", w.player_pw as u64),
        ("pwmax", w.player_max_pw as u64),
        ("xl", p.level as u64),
        ("exp", w.progress.exp),
        ("dlvl", w.depth as u64),
        ("moves", w.scheduler.turn),
    ];
    for (key, value) in got {
        assert_eq!(value.to_string(), t.end[key], "{name}: {key}");
    }
}

fn levelchange(name: &str) {
    let t = oracle::load(name);
    let mut w = world(&t);
    w.attach_tape(own_draws(&t));
    let mut events = w.wiz_level_change(14);
    assert_eq!(
        w.rank(),
        if name.ends_with("wizard") {
            "Enchanter"
        } else {
            "Warrior"
        }
    );
    events.extend(w.wiz_level_change(1));
    assert_eq!(w.tape_left(), 0, "{name}: C draws Rust did not make");
    assert_eq!(lines(&events), oracle::messages(&t), "{name}: messages");
    check_end(name, &w, &t);
}

#[test]
fn levelchange_valkyrie_gains_stealth_and_speed_and_loses_them() {
    levelchange("levelchange-valkyrie");
}

#[test]
fn levelchange_wizard_says_goodbye() {
    levelchange("levelchange-wizard");
}

fn quaff(name: &str, buc: Buc, depth: usize) {
    let t = oracle::load(name);
    let mut w = world(&t);
    w.depth = depth;
    let idx = carry(&mut w, "potion of gain level", ItemClass::Potion, buc);
    // the scenario never shows the potion, so drinking it teaches nothing
    let potion = w.arena.items_carried_by(w.player_id)[idx];
    w.arena.items[potion].obj.dknown = false;
    if depth > 1 {
        store_level_above(&mut w);
    }
    w.attach_tape(own_draws(&t));
    let events = w.step_player_action(ActionAst::Quaff(Some(idx)));
    assert_eq!(w.tape_left(), 0, "{name}: C draws Rust did not make");
    assert_eq!(lines(&events), oracle::messages(&t), "{name}: messages");
    check_end(name, &w, &t);
}

/// The scenario's level 1: lit floor everywhere with the teleport region
/// (10,5)-(10,5) for both directions (`des.teleport_region`).
fn store_level_above(w: &mut SimulationWorld) {
    let mut level = DungeonLevel::new_solid(Tile::Room);
    level.updest = Some(DestArea {
        area: Rect::new(10, 5, 0, 0),
        exclude: None,
    });
    let stored = StoredLevel {
        tmstamp: 0,
        level,
        monsters: Vec::new(),
        items: Vec::new(),
    };
    w.stored_levels
        .push(((BranchId::DungeonsOfDoom, 1), stored));
}

#[test]
fn an_uncursed_potion_of_gain_level_gives_a_level() {
    quaff("quaff-gain-level-uncursed", Buc::Uncursed, 1);
}

#[test]
fn a_blessed_potion_of_gain_level_lands_within_the_level() {
    quaff("quaff-gain-level-blessed", Buc::Blessed, 1);
}

#[test]
fn a_cursed_potion_of_gain_level_lifts_the_hero_to_the_level_above() {
    quaff("quaff-gain-level-cursed-dl2", Buc::Cursed, 2);
}

/// C `place_lregion` lands her in the level's teleport region, a monster
/// there moved away (oneshot), and C `ceiling()` names what she rises
/// through: a shop's, a temple's, or (in a corridor) a rock cavern.
#[test]
fn a_cursed_rise_lands_in_the_region_and_names_the_ceiling() {
    let t = oracle::load("quaff-gain-level-cursed-dl2");
    for (tile, room, line) in [
        (
            Tile::Room,
            Some(RoomType::Shop),
            "You rise up, through the shop's ceiling!",
        ),
        (
            Tile::Room,
            Some(RoomType::Temple {
                alignment: Alignment::Lawful,
            }),
            "You rise up, through the temple's ceiling!",
        ),
        (Tile::Corr, None, "You rise up, through the rock cavern!"),
    ] {
        let mut w = world(&t);
        w.depth = 2;
        w.level.set_tile(HERE, tile);
        let rooms = room.map(|r| Room::new(Rect::new(8, 3, 4, 4), r));
        w.level.sq.clear();
        w.level.set_rooms(rooms.into_iter().collect()); // `ceiling` asks in_rooms
        store_level_above(&mut w);
        let idx = carry(
            &mut w,
            "potion of gain level",
            ItemClass::Potion,
            Buc::Cursed,
        );
        let events = w.step_player_action(ActionAst::Quaff(Some(idx)));
        assert_eq!(lines(&events)[0], line);
        assert_eq!(w.arena.actors[w.player_id].coord, HERE, "the 1x1 region");
    }
}

#[test]
fn a_cursed_potion_of_gain_level_on_dl1_is_an_uneasy_feeling() {
    let t = oracle::load("quaff-gain-level-uncursed");
    let mut w = world(&t);
    let idx = carry(
        &mut w,
        "potion of gain level",
        ItemClass::Potion,
        Buc::Cursed,
    );
    let events = w.step_player_action(ActionAst::Quaff(Some(idx)));
    assert_eq!(lines(&events), ["You have an uneasy feeling."]);
    assert_eq!(w.depth, 1);
}

#[test]
fn a_wraith_corpse_gives_a_level() {
    let t = oracle::load("eat-wraith");
    let mut w = world(&t);
    let at = ItemLocation::CarriedBy(w.player_id);
    let mut corpse = w
        .ruleset
        .create_item_record("corpse", at, Buc::Uncursed)
        .unwrap();
    corpse.corpse_species = Some(CorpseSpecies::Vanilla("WRAITH".into()));
    let corpse = w.arena.spawn_item(corpse);
    let pack = w.arena.items_carried_by(w.player_id);
    let idx = pack.iter().position(|&i| i == corpse).unwrap();
    w.attach_tape(oracle::draws(&t));
    let events = w.step_player_action(ActionAst::Eat(idx));
    assert_eq!(w.tape_left(), 0, "eat-wraith: C draws Rust did not make");
    assert_eq!(lines(&events), oracle::messages(&t));
    check_end("eat-wraith", &w, &t);
}

#[test]
fn starting_hp_valkyrie_is_c() {
    // C u_init: newhp() at level 0 is role infix 14 + human 2; newpw() 1 + 1.
    let w = SimulationWorld::new_with_seed(5);
    let p = &w.arena.actors[w.player_id];
    assert_eq!((p.hp, p.max_hp), (16, 16));
    assert_eq!((w.player_pw, w.player_max_pw), (2, 2));
    assert_eq!(w.progress.hp_increments.first(), Some(&16));
    // Wizard: 10 + 2 HP; Pw 4 + rnd(3) + 1, no `enermod` at level 0.
    for seed in 0..8 {
        let config = CharacterConfig {
            role: RoleId::Wizard,
            ..CharacterConfig::default()
        };
        let w = SimulationWorld::new_with_character(seed, config);
        assert_eq!(w.arena.actors[w.player_id].max_hp, 12);
        assert!((6..=8).contains(&w.player_max_pw), "{}", w.player_max_pw);
    }
    // Monk: 2 + rnd(2) + human 1 is 4..5, and her starting spellbook's spell
    // (u_init.c ini_inv(M_spell[rn2(90) / 30])) lifts it to SPELL_LEV_PW(1).
    for seed in 0..12 {
        let config = CharacterConfig {
            role: RoleId::Monk,
            ..CharacterConfig::default()
        };
        let w = SimulationWorld::new_with_character(seed, config);
        assert_eq!((w.player_pw, w.player_max_pw), (5, 5), "seed {seed}");
    }
}

#[test]
fn ranged_kill_gives_experience_once() {
    let t = oracle::load("quaff-gain-level-uncursed");
    let mut w = world(&t);
    // a stream where the dagger hits: C's
    // rndencode draw (allmain.c:72) moved the old one
    w.rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(2);
    let idx = carry(&mut w, "dagger", ItemClass::Weapon, Buc::Uncursed);
    let worn_id = w.arena.items_carried_by(w.player_id)[idx];
    w.set_uquiver(Some(worn_id));
    let east = Coord::new_unchecked(11, 5);
    w.level.set_tile(east, Tile::Room);
    let newt = w.spawn_monster_near(MonsterSpeciesId::NEWT, east).unwrap();
    let m = w.arena.actors.get_mut(newt).unwrap();
    (m.coord, m.hp, m.level, m.ac) = (east, 1, 0, 8);
    let events = w.step_player_action(ActionAst::Fire(Direction::East));
    // `movemon` ends with dmonsfree (mon.c:1340): the dead are gone
    assert!(
        w.arena.actors.get(newt).is_none_or(|m| m.is_dead),
        "{:?}",
        lines(&events)
    );
    // C experience(): 1 + m_lev^2 for a newt; u.urexp gains 4 per point.
    assert_eq!((w.progress.exp, w.progress.urexp), (1, 4));
}

/// C experience() (exper.c): a giant eel (level 5, AC -1, speed 9; bite
/// 3d6, touch 0d0 AD_WRAP) is 1 + 25 + 16 + 3 (AT_TUCH) + 5 (AD_WRAP) = 50,
/// and 1000 more for its AD_WRAP attack as an S_EEL `if (!Amphibious)`:
/// not for a hero who wears an amulet of magical breathing.
#[test]
fn a_giant_eel_gives_its_drowning_bonus_unless_the_hero_breathes() {
    for breathing in [false, true] {
        let t = oracle::load("quaff-gain-level-uncursed");
        let mut w = world(&t);
        w.rng = rand::SeedableRng::seed_from_u64(10);
        if breathing {
            let amulet = "amulet of magical breathing";
            let idx = carry(&mut w, amulet, ItemClass::Amulet, Buc::Uncursed);
            let worn_id = w.arena.items_carried_by(w.player_id)[idx];
            w.setworn(Some(worn_id), nethacked_sim::WornMask::W_AMUL);
        }
        let east = Coord::new_unchecked(11, 5);
        // in water: on land an eel flees and loses points (minliquid, T2)
        w.level.set_tile(east, Tile::Pool);
        let eel = w
            .spawn_monster_near(MonsterSpeciesId::GIANT_EEL, east)
            .unwrap();
        let m = w.arena.actors.get_mut(eel).unwrap();
        (m.coord, m.hp, m.is_peaceful, m.level, m.ac) = (east, 1, false, 5, -1);
        let urexp0 = w.progress.urexp;
        for _ in 0..100 {
            if w.arena.actors.get(eel).is_none_or(|m| m.is_dead) {
                break;
            }
            let pid = w.player_id;
            let hero = w.arena.actors.get_mut(pid).unwrap();
            (hero.hp, hero.max_hp) = (500, 500);
            (w.hero.base_hp, w.hero.base_max_hp) = (500, 500);
            w.step_player_action(ActionAst::MeleeAttack(east));
        }
        assert!(
            w.arena.actors.get(eel).is_none_or(|m| m.is_dead),
            "the eel lives"
        );
        let want = if breathing { 50 } else { 1050 };
        // more_experienced: u.urexp gains 4 per point (pluslvl caps u.uexp).
        assert_eq!(w.progress.urexp - urexp0, 4 * want, "breathing {breathing}");
    }
}

#[test]
fn level_ability_goes_with_the_level_unless_gained_elsewhere() {
    let t = oracle::load("levelchange-valkyrie");
    let mut w = world(&t);
    w.wiz_level_change(3);
    assert!(w.stealth());
    assert_eq!(w.uprop(Prop::Stealth).intrinsic, FROMEXPER);
    // A level loss takes only what experience gave.
    w.wiz_level_change(2);
    assert!(!w.stealth());
    let mut w = world(&t);
    w.set_intrinsic(Prop::Stealth, FROMOUTSIDE);
    let events = w.wiz_level_change(3);
    assert!(!lines(&events).iter().any(|l| l.contains("stealthy")));
    w.wiz_level_change(2);
    assert!(w.stealth());
}
