//! M5c Q4: what the hero keeps of a mimic's pose (F138), and the rub that follows the wield
//! by itself. C's lines are the expected ones.

use nethacked_arena::{ActorId, MApType};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::symbols::cmap::S_vcdoor;
use nethacked_data::{create_monster_record, ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_dungeon::Posed;
use nethacked_sim::{ActionAst, Buc, Coord, SimulationWorld, Tile};

#[path = "support/one_hero.rs"]
#[allow(dead_code)]
mod one_hero;
#[path = "support/pack_hero.rs"]
#[allow(dead_code)]
mod pack_hero;
use pack_hero::{act, carry_spe, hero, index};

const FAR: Coord = Coord { x: 14, y: 5 };
const NEAR: Coord = Coord { x: 11, y: 5 };

fn otyp(kind: K) -> u32 {
    u32::from(kind.obj_index().c_otyp())
}

/// The hero at (10, 5) on a lit floor, and a giant mimic at `c` that poses as `look`.
fn mimic(c: Coord, shape: MApType, look: u32) -> (SimulationWorld, ActorId) {
    let mut w = hero();
    for (x, y) in (8..=16).flat_map(|x| (3..=7).map(move |y| (x, y))) {
        w.level.set_tile(Coord { x, y }, Tile::Room);
    }
    let rec = create_monster_record(M::GIANT_MIMIC, c, &mut w.rng.clone());
    let id = w.arena.spawn_actor(rec);
    w.arena.actors[id].mon.pose(shape, look);
    w.update_memory();
    (w, id)
}

/// She sees no more, and the mimic goes to the corner.
fn leaves(w: &mut SimulationWorld, id: ActorId) {
    w.set_intrinsic(Prop::Blinded, FROMOUTSIDE);
    w.arena.actors[id].coord = Coord { x: 16, y: 7 };
    w.update_memory();
}

// C: pager.c object_from_map (:366-374)
#[test]
fn a_pose_seen_up_close_is_known_from_afar() {
    let (mut w, id) = mimic(FAR, MApType::Object, otyp(K::POT_BOOZE));
    let far = w.look_at_object(FAR).unwrap();
    assert_eq!(far, "a potion");
    assert!(!w.arena.actors[id].mon.m_ap_dknown);
    w.arena.actors[id].coord = NEAR;
    let near = w.look_at_object(NEAR).unwrap();
    assert_ne!(near, far, "its look");
    assert!(w.arena.actors[id].mon.m_ap_dknown);
    w.arena.actors[id].coord = FAR;
    assert_eq!(w.look_at_object(FAR).unwrap(), near);
    // C: a new m_ap_type has no flag
    w.arena.actors[id]
        .mon
        .pose(MApType::Object, otyp(K::POT_BOOZE));
    assert_eq!(w.look_at_object(FAR).unwrap(), far);
    w.arena.actors[id].mon.m_ap_dknown = true;
    w.seemimic(id, &mut Vec::new());
    assert!(!w.arena.actors[id].mon.m_ap_dknown);
}

// C: display.c display_monster (:562), pager.c object_from_map (:346-349)
#[test]
fn what_a_mimic_that_left_posed_as_is_remembered() {
    let (mut w, id) = mimic(FAR, MApType::Object, otyp(K::STATUE));
    w.arena.actors[id].mon.mcorpsenm = Some(i32::from(M::NEWT.0));
    w.update_memory();
    leaves(&mut w, id);
    // an orc that she does not see there is not what she looks at
    let orc = create_monster_record(M::HILL_ORC, FAR, &mut w.rng.clone());
    let orc = w.arena.spawn_actor(orc);
    assert_eq!(w.disguise_shown(orc), None);
    let said = Some("a statue of a newt");
    assert_eq!(w.look_at_object(FAR).as_deref(), said);
    let save = w.to_save_json().unwrap();
    let mut loaded: SimulationWorld = serde_json::from_str(&save).unwrap();
    assert_eq!(loaded.level.posed, w.level.posed);
    assert_eq!(loaded.look_at_object(FAR).as_deref(), said);
    // C newsym: in sight again, the floor takes its place
    w.arena.actors.remove(orc);
    w.clear_intrinsic(Prop::Blinded, FROMOUTSIDE);
    w.vision_recalc();
    w.update_memory();
    assert_eq!(
        (w.look_at_object(FAR), w.level.posed.get(&FAR)),
        (None, None)
    );
}

// C: display.c display_monster (:541-560), map_invisible (:380)
#[test]
fn a_door_that_left_is_furniture_until_an_unseen_monster_is_felt() {
    let door = S_vcdoor as u32;
    let (mut w, id) = mimic(NEAR, MApType::Furniture, door);
    assert_eq!(w.disguise_shown(id), Some((MApType::Furniture, door)));
    leaves(&mut w, id);
    assert_eq!(w.level.posed.get(&NEAR), Some(&Posed::Furniture(door)));
    assert_eq!(w.look_at_object(NEAR), None);
    let orc = create_monster_record(M::HILL_ORC, NEAR, &mut w.rng.clone());
    let orc = w.arena.spawn_actor(orc);
    assert!(w.attack_checks(orc, None, false, &mut Vec::new()));
    assert!(w.level.remembered_unseen.contains(&NEAR));
    assert_eq!(w.level.posed.get(&NEAR), None);
}

// C: apply.c dorub (:1806-1812); cmd.c rhack
#[test]
fn the_rub_follows_the_wield_by_itself() {
    let mut w = hero();
    let lamp = carry_spe(&mut w, K::OIL_LAMP, Buc::Uncursed, 0);
    let rub = ActionAst::Rub(index(&w, lamp));
    let turn = w.scheduler.turn;
    let said = act(&mut w, rub);
    assert!(said[0].starts_with("You now wield "), "{said:?}");
    assert_eq!(said[1..], ["Nothing happens."]);
    assert_eq!(w.scheduler.turn, turn + 2, "a turn for each");
    assert_eq!(w.moveloop.canned_rub, None);
}

// C: allmain.c stop_occupation (:695), hack.c nomul (:4172)
#[test]
fn a_blow_drops_the_rub_that_waits() {
    let mut w = hero();
    let lamp = carry_spe(&mut w, K::OIL_LAMP, Buc::Uncursed, 0);
    let next = Coord { x: 11, y: 5 };
    w.level.set_tile(next, Tile::Room);
    let hound = create_monster_record(M::JACKAL, next, &mut w.rng.clone());
    let hound = w.arena.spawn_actor(hound);
    let m = &mut w.arena.actors[hound];
    (m.is_peaceful, m.mon.msleeping, m.mon.mcanmove) = (false, false, true);
    m.movement = 12;
    w.arena.actors[w.player_id].hp = 500;
    let rub = ActionAst::Rub(index(&w, lamp));
    let said = act(&mut w, rub);
    assert!(said.iter().any(|l| l.contains("jackal")), "{said:?}");
    assert!(!said.iter().any(|l| l == "Nothing happens."), "{said:?}");
    assert_eq!((w.uwep(), w.moveloop.canned_rub), (Some(lamp), None));
}
