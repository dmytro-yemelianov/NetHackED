//! Weapon skills as C's `weapon.c`: `skill_init` over the starting pack,
//! practice through `use_skill`, the slots and `#enhance`, and the object
//! terms of a hit (`hitval`, `dmgval`), through `step_player_action`. The
//! `enhance` trace (a Ranger) is replayed on a Knight, who also starts
//! unskilled in spear.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::skills::{can_advance, could_advance, practice_needed_to_advance};
use nethacked_data::{
    create_item_record, create_monster_record, role_skill_max, CharacterConfig, ItemKindId as K,
    MonsterSpeciesId, RoleId,
};
use nethacked_sim::oracle::{self, TraceEvent};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Buc, Coord, ItemClass, Locale, Skill, SkillLevel, Tile};

#[path = "support/aim.rs"]
mod aim;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// A new hero of `role`, alone on lit floor with St and Dx 10, 5000 HP.
fn hero(role: RoleId) -> SimulationWorld {
    let config = CharacterConfig {
        role,
        ..CharacterConfig::default()
    };
    let mut w = one_hero::with(3, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    (w.progress.attr_base[0], w.progress.attr_max[0]) = (10, 10);
    (w.progress.attr_base[3], w.progress.attr_max[3]) = (10, 10);
    let p = &mut w.arena.actors[pid];
    (p.hp, p.max_hp) = (5000, 5000);
    w.hero.base_hp = 5000;
    w.hero.base_max_hp = 5000;
    w
}

/// Carries and wields a new `kind`.
fn wield(w: &mut SimulationWorld, kind: K, buc: Buc) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let id = w.arena.spawn_item(create_item_record(kind, at, buc));
    w.set_uwep(Some(id));
    id
}

/// A `species` east of the hero that never moves, with `ac` and 100000 HP.
fn target(w: &mut SimulationWorld, species: MonsterSpeciesId, ac: i32) -> (ActorId, Coord) {
    let p = w.arena.actors[w.player_id].coord;
    let east = Coord::new_unchecked(p.x + 1, p.y);
    w.level.set_tile(east, Tile::Room);
    let mut rng = <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0);
    let mut mon = create_monster_record(species, east, &mut rng);
    (mon.speed, mon.hp, mon.max_hp) = (0, 100_000, 100_000);
    let id = w.arena.spawn_actor(mon);
    aim::aim_at(w, id, ac);
    (id, east)
}

/// One swing where every C draw is `v % x` (`rnd(x)` is `v % x + 1`):
/// the lines and the damage landed, if the swing hit.
fn swing(w: &mut SimulationWorld, at: Coord, v: u64) -> (Vec<String>, Option<u32>) {
    w.attach_raw(vec![v; 4096]);
    let events = w.step_player_action(ActionAst::MeleeAttack(at));
    w.attach_raw(Vec::new());
    let mut lines = Vec::new();
    let mut landed = None;
    for e in events {
        match e {
            GameEvent::LogMessage { text } => lines.push(text),
            GameEvent::AttackLanded { damage, .. } => landed = landed.or(Some(damage)),
            _ => {}
        }
    }
    (lines, landed)
}

#[test]
fn new_valkyrie_skills() {
    let w = hero(RoleId::Valkyrie);
    let t = &w.hero.skills;
    assert_eq!(t.level(Skill::Spear), SkillLevel::Basic);
    assert_eq!(t.level(Skill::Dagger), SkillLevel::Basic);
    assert_eq!(t.level(Skill::LongSword), SkillLevel::Unskilled);
    assert_eq!(t.max_level(Skill::LongSword), SkillLevel::Expert);
    // weapon.c:1784: a bare-handed maximum above Expert starts Basic.
    assert!(t.max_level(Skill::BareHanded) <= SkillLevel::Expert);
    assert_eq!(t.level(Skill::Bow), SkillLevel::Restricted);
    // weapon.c:1801: the practice of the level already reached.
    assert_eq!(
        t.practice(Skill::Spear),
        practice_needed_to_advance(SkillLevel::Unskilled)
    );
    assert_eq!(t.practice(Skill::LongSword), 0);
    // F28: every role, over its real pack (a Barbarian's second kit too).
    for role in [
        RoleId::Barbarian,
        RoleId::Knight,
        RoleId::Rogue,
        RoleId::Wizard,
    ] {
        for seed in 1..9 {
            let config = CharacterConfig {
                role,
                ..CharacterConfig::default()
            };
            let w = SimulationWorld::new_with_character(seed, config);
            for id in w.arena.items_carried_by(w.player_id) {
                let item = &w.arena.items[id];
                let def = w.ruleset.item(&item.name).and_then(|d| d.id);
                let Some((skill, negated)) = def.and_then(nethacked_data::item_skill_id) else {
                    continue;
                };
                let ammo = negated && matches!(skill, Skill::Bow | Skill::Sling | Skill::Crossbow);
                if matches!(item.class, ItemClass::Weapon | ItemClass::Tool) && !ammo {
                    let level = w.hero.skills.level(skill);
                    assert!(level >= SkillLevel::Basic, "{role:?} {}", item.name);
                }
            }
            for skill in Skill::ALL {
                let restricted = role_skill_max(role, skill) == SkillLevel::Restricted;
                if !restricted {
                    assert!(!w.hero.skills.restricted(skill), "{role:?} {skill:?}");
                }
            }
        }
    }
}

#[test]
fn practice_reaches_can_advance() {
    // A Tourist starts unskilled in dagger, with Expert its maximum.
    let mut w = hero(RoleId::Tourist);
    wield(&mut w, K::DAGGER, Buc::Uncursed);
    let (_, east) = target(&mut w, MonsterSpeciesId::JACKAL, 30);
    assert_eq!(w.hero.skills.level(Skill::Dagger), SkillLevel::Unskilled);
    assert_eq!(w.hero.skills.available_slots, 0);
    // rnd(4) = 1: a minimal hit trains nothing (uhitm.c:946).
    let (_, landed) = swing(&mut w, east, 4);
    assert!(landed.is_some());
    assert_eq!(w.hero.skills.practice(Skill::Dagger), 0);
    // rnd(4) = 2: each hit trains; no slot yet at XL 1.
    for n in 1..=20 {
        let (lines, landed) = swing(&mut w, east, 1);
        assert!(landed.is_some());
        assert!(!lines.iter().any(|l| l.contains("confident")), "{lines:?}");
        assert_eq!(w.hero.skills.practice(Skill::Dagger), n);
    }
    assert!(!can_advance(&w.hero.skills, Skill::Dagger));
    assert!(could_advance(&w.hero.skills, Skill::Dagger));
    // XL 2 (a potion of gain level) gives the slot.
    let at = ItemLocation::CarriedBy(w.player_id);
    let potion = w
        .arena
        .spawn_item(create_item_record(K::POT_GAIN_LEVEL, at, Buc::Uncursed));
    let idx = w
        .arena
        .items_carried_by(w.player_id)
        .iter()
        .position(|&i| i == potion);
    w.step_player_action(ActionAst::Quaff(Some(idx.unwrap())));
    assert_eq!(w.arena.actors[w.player_id].level, 2);
    assert_eq!(w.hero.skills.available_slots, 1);
    assert!(can_advance(&w.hero.skills, Skill::Dagger));
}

#[test]
fn enhance_spends_slots() {
    let mut w = hero(RoleId::Tourist);
    let turn = w.scheduler.turn;
    w.hero.skills.available_slots = 3;
    w.hero.skills.advance.insert(Skill::Dagger, 20);
    w.hero.skills.advance.insert(Skill::Knife, 20);
    let events = w.step_player_action(ActionAst::Enhance(Skill::Dagger));
    let lines: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    // weapon.c:1204, then :1399 (knife can still be advanced).
    let want = [
        "You are now more skilled in dagger.",
        "You feel you could be more dangerous!",
    ];
    assert_eq!(lines, want);
    let t = &w.hero.skills;
    assert_eq!(t.level(Skill::Dagger), SkillLevel::Basic);
    assert_eq!(t.available_slots, 2);
    assert_eq!(t.record, vec![Skill::Dagger]);
    assert_eq!(w.scheduler.turn, turn, "#enhance takes no time");
    // Basic -> Skilled needs 80 practice: nothing happens.
    assert!(w
        .step_player_action(ActionAst::Enhance(Skill::Dagger))
        .is_empty());
    // A Knight's dagger peaks at Basic: "most".
    let mut k = hero(RoleId::Knight);
    k.hero.skills.available_slots = 1;
    k.hero.skills.advance.insert(Skill::Dagger, 20);
    let events = k.step_player_action(ActionAst::Enhance(Skill::Dagger));
    let most = GameEvent::LogMessage {
        text: "You are now most skilled in dagger.".into(),
    };
    assert_eq!(events, vec![most]);
    assert_eq!(k.hero.skills.available_slots, 0);
}

#[test]
fn restricted_skill_never_advances() {
    let mut w = hero(RoleId::Valkyrie);
    assert_eq!(
        role_skill_max(RoleId::Valkyrie, Skill::Whip),
        SkillLevel::Restricted
    );
    wield(&mut w, K::BULLWHIP, Buc::Uncursed);
    let (_, east) = target(&mut w, MonsterSpeciesId::JACKAL, 30);
    w.hero.skills.available_slots = 5;
    for _ in 0..30 {
        let (_, landed) = swing(&mut w, east, 1);
        assert!(landed.is_some());
    }
    let t = &w.hero.skills;
    assert_eq!(t.practice(Skill::Whip), 0);
    assert!(!can_advance(t, Skill::Whip) && !could_advance(t, Skill::Whip));
    assert!(w
        .step_player_action(ActionAst::Enhance(Skill::Whip))
        .is_empty());
    assert_eq!(w.hero.skills.level(Skill::Whip), SkillLevel::Restricted);
    assert_eq!(w.hero.skills.available_slots, 5);
}

/// The lowest target AC a swing with `buc` daggers hits at, every draw 1.
fn lowest_hit_ac(species: MonsterSpeciesId, buc: Buc) -> i32 {
    (-20..20)
        .find(|&ac| {
            let mut w = hero(RoleId::Valkyrie);
            wield(&mut w, K::DAGGER, buc);
            let (_, east) = target(&mut w, species, ac);
            swing(&mut w, east, 1).1.is_some()
        })
        .expect("some AC is hit")
}

/// The damage of one swing with `buc` daggers, every draw 1.
fn damage(species: MonsterSpeciesId, buc: Buc) -> Option<u32> {
    let mut w = hero(RoleId::Valkyrie);
    wield(&mut w, K::DAGGER, buc);
    let (_, east) = target(&mut w, species, 30);
    swing(&mut w, east, 1).1
}

#[test]
fn blessed_weapon_bonus_against_undead() {
    let (zombie, jackal) = (MonsterSpeciesId::KOBOLD_ZOMBIE, MonsterSpeciesId::JACKAL);
    // hitval (weapon.c:164): +2 to hit, against undead only.
    let blessed = lowest_hit_ac(zombie, Buc::Blessed);
    assert_eq!(lowest_hit_ac(zombie, Buc::Uncursed), blessed + 2);
    assert_eq!(
        lowest_hit_ac(jackal, Buc::Blessed),
        lowest_hit_ac(jackal, Buc::Uncursed)
    );
    // dmgval (weapon.c:327): rnd(4) more, against undead only. A Valkyrie's
    // dagger is Basic: no skill bonus; St 10: no Str bonus.
    assert_eq!(damage(zombie, Buc::Uncursed), Some(2));
    assert_eq!(damage(zombie, Buc::Blessed), Some(4));
    assert_eq!(damage(jackal, Buc::Blessed), Some(2));
}

#[test]
fn large_monster_uses_large_dice() {
    let swing_at = |species| {
        let mut w = hero(RoleId::Valkyrie);
        wield(&mut w, K::TWO_HANDED_SWORD, Buc::Uncursed);
        let skills = &mut w.hero.skills.skills;
        skills.insert(Skill::TwoHandedSword, SkillLevel::Basic);
        let (_, east) = target(&mut w, species, 30);
        swing(&mut w, east, 1).1
    };
    // weapon.c:265 small: rnd(12) = 2. weapon.c:227, :260 large:
    // rnd(6) + d(2, 6) = 2 + 2 + 2.
    assert_eq!(swing_at(MonsterSpeciesId::JACKAL), Some(2));
    assert_eq!(swing_at(MonsterSpeciesId::RED_DRAGON), Some(6));
}

/// The `menu` row of `skill` in the trace's `n`th `#enhance` menu: its
/// level name and practice.
fn menu_row(t: &oracle::Trace, n: usize, skill: &str) -> (String, u16) {
    let mut menus = t
        .events
        .split(|e| matches!(e, TraceEvent::Cmd(c) if c == "ext enhance"));
    let menu = menus.nth(n + 1).expect("menu");
    let row = menu.iter().find_map(|e| match e {
        TraceEvent::Menu(m) if m.trim_start().starts_with(skill) => Some(m.clone()),
        _ => None,
    });
    let row = row.expect("row");
    let words: Vec<&str> = row.split_whitespace().collect();
    let practice = words[words.len() - 2]
        .split('(')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    (words[words.len() - 3].to_string(), practice)
}

#[test]
fn enhance_trace_replays() {
    let t = oracle::load("enhance");
    let mut w = hero(RoleId::Knight);
    let xl: u8 = t.header["xl"].parse().unwrap();
    // C's script raised her from XL 1: one slot a level.
    w.hero.skills.available_slots = xl - 1;
    assert_eq!(w.hero.skills.level(Skill::Spear), SkillLevel::Unskilled);
    wield(&mut w, K::SPEAR, Buc::Uncursed);
    let (_, east) = target(&mut w, MonsterSpeciesId::STONE_GOLEM, 30);
    // Each of C's hits, with its dmgval roll (rnd(8): a large target).
    let msgs = oracle::messages(&t);
    let confident = msgs.iter().position(|m| m.contains("confident")).unwrap();
    let rolls = oracle::draws(&t)
        .into_iter()
        .filter(|d| d.site.starts_with("dmgval "));
    let mut trained = 0;
    for d in rolls {
        let v = d.result as u64 - 1 + 40;
        let (lines, landed) = swing(&mut w, east, v);
        assert!(landed.is_some());
        trained += u16::from(d.result > 1);
        assert_eq!(w.hero.skills.practice(Skill::Spear), trained);
        if let Some(at) = lines.iter().position(|l| l.contains("confident")) {
            // C's two lines, in C's order (uhitm.c:1498, hack.c:1862).
            assert_eq!(trained, 20);
            assert_eq!(lines[at..at + 2], msgs[confident..confident + 2]);
        }
    }
    let (level, practice) = menu_row(&t, 0, "spear");
    assert_eq!((level.as_str(), practice), ("Unskilled", trained));
    let turn = w.scheduler.turn;
    let events = w.step_player_action(ActionAst::Enhance(Skill::Spear));
    let picked = msgs.iter().position(|m| m.contains("skilled in")).unwrap();
    let text = GameEvent::LogMessage {
        text: msgs[picked].clone(),
    };
    assert_eq!(events, vec![text]);
    let (level, practice) = menu_row(&t, 1, "spear");
    assert_eq!(
        (level.as_str(), practice),
        ("Basic", w.hero.skills.practice(Skill::Spear))
    );
    assert_eq!(w.hero.skills.level(Skill::Spear), SkillLevel::Basic);
    // The second #enhance advances nothing; neither takes time.
    assert!(w
        .step_player_action(ActionAst::Enhance(Skill::Spear))
        .is_empty());
    assert_eq!(w.scheduler.turn, turn);
}
