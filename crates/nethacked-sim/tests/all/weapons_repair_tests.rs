//! The M3 review's weapons findings, each as C does it, through
//! `step_player_action`: a welded weapon kept by `d` and the container,
//! a refused counted `Q` that leaves one stack, `f`'s "You ready:", a
//! volley ended by death or life saving, a skipping rock, the second
//! punch's to-hit with the alternate weapon, and the names in the weld,
//! two-weapon and cockatrice texts.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{
    create_item_record, create_monster_record, CharacterConfig, ItemKindId as K, MonsterSpeciesId,
    RoleId, WornMask,
};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Buc, Coord, Direction, Locale, Skill, SkillLevel, Tile};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const HERE: Coord = Coord::new_unchecked(10, 5);
const EAST: Coord = Coord::new_unchecked(11, 5);

/// A new hero of `role` at (10,5), alone, with nothing carried, St and Dx
/// 10 and 5000 HP, in a lit room from (5,1) to (20,9) walled by stone.
fn hero(role: RoleId) -> SimulationWorld {
    let config = CharacterConfig {
        role,
        ..CharacterConfig::default()
    };
    let mut w = one_hero::with(3, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, nethacked_sim::ALL_WORN);
    // Freed last-first, so new items take the slots (and letters) in order.
    let mut gone: Vec<_> = w.arena.items.iter().map(|(id, _)| id).collect();
    gone.reverse();
    for id in gone {
        w.arena.destroy_item(id);
    }
    (w.level.flags.nfountains, w.level.flags.nsinks) = (0, 0);
    w.level.rooms.clear(); // without rooms the level is lit
    w.level.lit = None; // no grid of light: the rooms answer
    w.lastinvnr = 3; // a kit of four
    for x in 4..=21 {
        for y in 0..=10 {
            let room = (5..=20).contains(&x) && (1..=9).contains(&y);
            let tile = if room { Tile::Room } else { Tile::Stone };
            w.level.set_tile(Coord::new_unchecked(x, y), tile);
        }
    }
    w.arena.actors[pid].coord = HERE;
    (w.progress.attr_base[0], w.progress.attr_max[0]) = (10, 10);
    (w.progress.attr_base[3], w.progress.attr_max[3]) = (10, 10);
    let p = &mut w.arena.actors[pid];
    (p.hp, p.max_hp) = (5000, 5000);
    w.hero.base_hp = 5000;
    w.hero.base_max_hp = 5000;
    w.player_luck = 0;
    w
}

/// Carries a new `kind` with `buc`, `spe` and `quan`.
fn carry(w: &mut SimulationWorld, kind: K, buc: Buc, spe: i8, quan: u32) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let mut item = create_item_record(kind, at, buc);
    item.enchantment = spe;
    item.weight = item.weight / item.quantity.max(1) * quan;
    item.quantity = quan;
    w.arena.spawn_item(item)
}

fn index(w: &SimulationWorld, id: ItemId) -> usize {
    let carried = w.arena.items_carried_by(w.player_id);
    carried.iter().position(|c| *c == id).unwrap()
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// Runs `action`: its lines, and whether it took time.
fn act(w: &mut SimulationWorld, action: ActionAst) -> (Vec<String>, bool) {
    let turn = (w.scheduler.turn, w.scheduler.hero_energy);
    let events = w.step_player_action(action);
    let took = (w.scheduler.turn, w.scheduler.hero_energy) != turn;
    (lines(&events), took)
}

/// A `species` east of the hero that never moves, with `ac` and `hp`.
fn target(w: &mut SimulationWorld, species: MonsterSpeciesId, ac: i32, hp: u32) -> ActorId {
    let mut rng = <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0);
    let mut mon = create_monster_record(species, EAST, &mut rng);
    (mon.ac, mon.speed, mon.hp, mon.max_hp) = (ac, 0, hp, hp);
    w.arena.spawn_actor(mon)
}

/// A cursed two-handed sword, wielded: it welds.
fn welded_sword(w: &mut SimulationWorld) -> ItemId {
    let sword = carry(w, K::TWO_HANDED_SWORD, Buc::Cursed, 0, 1);
    let idx = index(w, sword);
    let (said, _) = act(w, ActionAst::Wield(idx));
    assert_eq!(said, ["The two-handed sword welds itself to your hands!"]);
    sword
}

// C: do.c drop -> canletgo
#[test]
fn welded_weapon_cannot_be_dropped() {
    let mut w = hero(RoleId::Valkyrie);
    let sword = welded_sword(&mut w);
    let idx = index(&w, sword);
    let (said, took) = act(&mut w, ActionAst::Drop(idx));
    assert_eq!(said, ["You cannot drop something welded to your hands."]);
    assert!(!took, "ECMD_FAIL");
    assert_eq!(w.uwep(), Some(sword));
    let held = ItemLocation::CarriedBy(w.player_id);
    assert_eq!(w.arena.items[sword].location, held);
}

// C: pickup.c in_container -> weldmsg; menu_loot's one pick takes time
#[test]
fn welded_weapon_cannot_be_stashed() {
    let mut w = hero(RoleId::Valkyrie);
    let sword = welded_sword(&mut w);
    let sack = carry(&mut w, K::SACK, Buc::Uncursed, 0, 1);
    assert!(w.arena.items[sack].is_container);
    let action = ActionAst::PutInContainer {
        item_index: index(&w, sword),
        container_index: index(&w, sack),
    };
    let (said, took) = act(&mut w, action);
    assert_eq!(said, ["Your two-handed sword is welded to your hands!"]);
    assert!(took);
    assert_eq!(w.uwep(), Some(sword));
    let held = ItemLocation::CarriedBy(w.player_id);
    assert_eq!(w.arena.items[sword].location, held);
}

// C: wield.c doquiver_core -> unsplitobj
#[test]
fn refused_counted_quiver_keeps_one_stack() {
    let mut w = hero(RoleId::Valkyrie);
    let daggers = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 5);
    let weight = w.arena.items[daggers].weight;
    w.set_uquiver(Some(daggers));
    let action = ActionAst::QuiverCount {
        item: daggers,
        count: 3,
    };
    let (said, took) = act(&mut w, action);
    assert_eq!(said, ["That ammunition is already readied!"]);
    assert!(!took);
    assert_eq!(w.arena.items_carried_by(w.player_id), [daggers]);
    let stack = &w.arena.items[daggers];
    assert_eq!((stack.quantity, stack.weight), (5, weight));
    assert_eq!(w.uquiver(), Some(daggers));
    // Part of the gold is refused, and the gold stays one stack.
    let gold = carry(&mut w, K::GOLD_PIECE, Buc::Uncursed, 0, 50);
    w.arena.items[gold].obj.bknown = false; // as mksobj leaves it
    let action = ActionAst::QuiverCount {
        item: gold,
        count: 3,
    };
    let (said, took) = act(&mut w, action);
    assert_eq!(said, ["You can't ready only part of your gold."]);
    assert!(!took);
    assert_eq!(w.arena.items_carried_by(w.player_id), [daggers, gold]);
    assert_eq!(w.arena.items[gold].quantity, 50);
}

// C: dothrow.c dofire -> doquiver_core("fire")
#[test]
fn readying_to_fire_says_you_ready() {
    let mut w = hero(RoleId::Valkyrie);
    let daggers = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 5);
    // prinv before setuqwep: no "(at the ready)"
    let said = lines(&w.ready_to_fire(daggers, 0));
    assert_eq!(said, ["You ready: a - 5 +0 daggers."]);
    assert_eq!(w.uquiver(), Some(daggers));
    // With a count, the part is readied in its own slot: the letter after
    // the kit's four (C finish_splitting).
    w.set_uquiver(None);
    let said = lines(&w.ready_to_fire(daggers, 2));
    assert_eq!(said, ["You ready: e - 2 +0 daggers."]);
    let part = w.uquiver().expect("the part is readied");
    assert_eq!(w.arena.items[part].quantity, 2);
    assert_eq!(w.arena.items[daggers].quantity, 3);
}

/// `t` of the carried `id` toward `dir`, every draw from `raw`.
fn throw(w: &mut SimulationWorld, id: ItemId, dir: Direction, raw: Vec<u64>) -> Vec<String> {
    let item = index(w, id);
    w.attach_raw(raw);
    let action = ActionAst::Throw {
        item,
        count: None,
        shotlimit: None,
        dir: Some(dir),
    };
    act(w, action).0
}

/// A Valkyrie at 1 HP of 20 throws Expert daggers up: two, by raw draws
/// of 1. The first falls on her head and kills her.
fn dying_volley(lifesaver: bool) -> (SimulationWorld, ItemId, Vec<String>) {
    let mut w = hero(RoleId::Valkyrie);
    let pid = w.player_id;
    (w.arena.actors[pid].hp, w.arena.actors[pid].max_hp) = (1, 20);
    (w.hero.base_hp, w.hero.base_max_hp) = (1, 20);
    if lifesaver {
        let amulet = carry(&mut w, K::AMULET_OF_LIFE_SAVING, Buc::Uncursed, 0, 1);
        w.setworn(Some(amulet), WornMask::W_AMUL);
    }
    w.hero
        .skills
        .skills
        .insert(Skill::Dagger, SkillLevel::Expert);
    let daggers = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 5);
    let said = throw(&mut w, daggers, Direction::Up, vec![1; 4096]);
    assert_eq!(said[0], "You throw 2 daggers.");
    (w, daggers, said)
}

fn ceiling_lines(said: &[String]) -> usize {
    said.iter()
        .filter(|l| l.contains("hits the ceiling"))
        .count()
}

// C: end.c savelife -> dothrow.c endmultishot(FALSE)
#[test]
fn life_saving_ends_the_volley() {
    let (w, daggers, said) = dying_volley(true);
    let saved = said
        .iter()
        .position(|l| l == "The medallion crumbles to dust!");
    let saved = saved.expect("life saved");
    assert_eq!(ceiling_lines(&said), 1, "{said:?}");
    assert!(
        !said[saved..].iter().any(|l| l.contains("dagger")),
        "{said:?}"
    );
    assert!(w.ending.game.is_none());
    assert_eq!(w.arena.items[daggers].quantity, 4);
}

// C: end.c done -> the game is over, nothing more is thrown
#[test]
fn death_ends_the_volley() {
    let (w, daggers, said) = dying_volley(false);
    assert_eq!(ceiling_lines(&said), 1, "{said:?}");
    assert!(w.ending.game.is_some());
    assert_eq!(w.arena.items[daggers].quantity, 4);
}

// C: zap.c bhit -> skiprange (rnd(1), rnd(3)), then !rn2(3)
#[test]
fn a_rock_skips_over_water() {
    let mut w = hero(RoleId::Valkyrie);
    let pool = Coord::new_unchecked(11, 5);
    w.level.set_tile(pool, Tile::Pool);
    let rock = carry(&mut w, K::ROCK, Buc::Uncursed, 0, 1);
    // range 5: the rock skips at (11,5), 4 left, and flies on to (15,5)
    let said = throw(&mut w, rock, Direction::East, vec![0; 4096]);
    assert_eq!(said, ["The rock skips."]);
    let landed = ItemLocation::Floor(Coord::new_unchecked(15, 5));
    assert_eq!(w.arena.items[rock].location, landed);
}

// C: zap.c bhit draws its three before thitmonst's d20
#[test]
fn a_thrown_rock_draws_the_skip_before_the_to_hit() {
    let mut w = hero(RoleId::Valkyrie);
    target(&mut w, MonsterSpeciesId::STRAW_GOLEM, 10, 20);
    let rock = carry(&mut w, K::ROCK, Buc::Uncursed, 0, 1);
    // bhit: rnd(1), rnd(3), rn2(3) = 1 (no skip); then the d20 rolls 1
    let mut raw = vec![19, 19, 19];
    raw.resize(4096, 0);
    let said = throw(&mut w, rock, Direction::East, raw);
    assert_eq!(said[0], "The rock hits the straw golem.", "{said:?}");
}

// C: zap.c bhit: in the skip, a monster in the water is passed over
#[test]
fn a_skipping_rock_passes_over_an_eel() {
    let mut w = hero(RoleId::Valkyrie);
    for x in 11..=13 {
        let at = Coord::new_unchecked(x, 5);
        w.level.set_tile(at, Tile::Pool);
    }
    let at = Coord::new_unchecked(12, 5);
    let mut rng = <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0);
    let mut eel = create_monster_record(MonsterSpeciesId::GIANT_EEL, at, &mut rng);
    eel.speed = 0;
    w.arena.spawn_actor(eel);
    let rock = carry(&mut w, K::ROCK, Buc::Uncursed, 0, 1);
    // skiprange: start 5 - rnd(1) = 4, end 4 - rnd(3) = 1; allow_skip
    let mut raw = vec![0, 2, 0];
    raw.resize(4096, 0);
    let said = throw(&mut w, rock, Direction::East, raw);
    let want = ["The rock skips.", "The rock passes over the giant eel."];
    assert_eq!(said, want);
    let landed = ItemLocation::Floor(Coord::new_unchecked(15, 5));
    assert_eq!(w.arena.items[rock].location, landed);
}

// C: uhitm.c hitum: the second to-hit is find_roll_to_hit(uswapwep)
#[test]
fn the_second_punch_rolls_with_the_alternate_weapon() {
    let mut w = hero(RoleId::Valkyrie);
    let skills = &mut w.hero.skills.skills;
    skills.insert(Skill::BareHanded, SkillLevel::Skilled);
    skills.insert(Skill::Dagger, SkillLevel::Basic);
    let dagger = carry(&mut w, K::DAGGER, Buc::Uncursed, 7, 1);
    w.set_uswapwep(Some(dagger));
    target(&mut w, MonsterSpeciesId::STRAW_GOLEM, 5, 20);
    // rn2(5) = 0: a double punch; each d20 is 16. The first to-hit is
    // 8 + 3 (bare hands), a miss; the second 8 + hitval 9 + 0, a hit.
    w.attach_raw(vec![15; 4096]);
    let events = w.step_player_action(ActionAst::MeleeAttack(EAST));
    let landed = |e: &&GameEvent| matches!(e, GameEvent::AttackLanded { .. });
    assert_eq!(events.iter().filter(landed).count(), 1, "{events:?}");
}

// C: objnam.c aobjnam's count, for wield.c:203, weldmsg and drop_uswapwep
#[test]
fn weld_texts_count_a_stack() {
    let mut w = hero(RoleId::Valkyrie);
    let daggers = carry(&mut w, K::DAGGER, Buc::Cursed, 0, 3);
    let idx = index(&w, daggers);
    let (said, _) = act(&mut w, ActionAst::Wield(idx));
    let weld = "The 3 daggers weld themselves to your dominant right hand!";
    assert_eq!(said, [weld]);
    let (said, took) = act(&mut w, ActionAst::WieldHands);
    assert_eq!(said, ["Your 3 daggers are welded to your hand!"]);
    assert!(!took);
    let mut w = hero(RoleId::Valkyrie);
    let sword = carry(&mut w, K::LONG_SWORD, Buc::Uncursed, 0, 1);
    let daggers = carry(&mut w, K::DAGGER, Buc::Cursed, 0, 3);
    w.set_uwep(Some(sword));
    w.set_uswapwep(Some(daggers));
    let (said, _) = act(&mut w, ActionAst::TwoWeapon);
    let drops = "Your 3 daggers evade your grasp and drop from your left hand!";
    assert_eq!(said, [drops]);
}

/// A cockatrice corpse carried by the hero.
fn cockatrice(w: &mut SimulationWorld) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let corpse = w.ruleset.create_corpse_record("cockatrice", at).unwrap();
    w.arena.spawn_item(corpse)
}

// C: dothrow.c throw_obj -> killer_xname: "a cockatrice corpse"
#[test]
fn a_thrown_cockatrice_corpse_names_its_killer_with_an_article() {
    let mut w = hero(RoleId::Valkyrie);
    let corpse = cockatrice(&mut w);
    throw(&mut w, corpse, Direction::East, vec![0; 4096]);
    let end = w.ending.game.as_ref().expect("stoned");
    assert_eq!(end.killer.name, "throwing a cockatrice corpse bare-handed");
}

// C: do_wear.c wielding_corpse: corpse_xname(CXN_ARTICLE), killer_xname
#[test]
fn removing_gloves_while_wielding_a_cockatrice_corpse() {
    let mut w = hero(RoleId::Valkyrie);
    let gloves = carry(&mut w, K::LEATHER_GLOVES, Buc::Uncursed, 0, 1);
    w.setworn(Some(gloves), WornMask::W_ARMG);
    let corpse = cockatrice(&mut w);
    w.set_uwep(Some(corpse));
    let idx = index(&w, gloves);
    let (said, _) = act(&mut w, ActionAst::TakeOff(idx));
    let line = "You now wield a cockatrice corpse in your bare hands.".to_string();
    assert!(said.contains(&line), "{said:?}");
    let end = w.ending.game.as_ref().expect("stoned");
    let killer = "removing gloves while wielding a cockatrice corpse";
    assert_eq!(end.killer.name, killer);
}

// C: do_wear.c wielding_corpse: strsubst(simpleonames(how), "set of ", "")
#[test]
fn removing_dragon_scales_while_wielding_a_cockatrice_corpse() {
    let mut w = hero(RoleId::Valkyrie);
    let scales = carry(&mut w, K::YELLOW_DRAGON_SCALES, Buc::Uncursed, 0, 1);
    w.setworn(Some(scales), WornMask::W_ARM);
    let corpse = cockatrice(&mut w);
    w.set_uwep(Some(corpse));
    let idx = index(&w, scales);
    let (mut said, _) = act(&mut w, ActionAst::TakeOff(idx));
    // the suit's delay: the hero waits until it is off
    for _ in 0..10 {
        if w.ending.game.is_some() {
            break;
        }
        said.extend(act(&mut w, ActionAst::Wait).0);
    }
    let line = "You are wielding a cockatrice corpse in your bare hands.".to_string();
    assert!(said.contains(&line), "{said:?}");
    let end = w.ending.game.as_ref().expect("stoned");
    let killer = "removing yellow dragon scales while wielding a cockatrice corpse";
    assert_eq!(end.killer.name, killer);
}
