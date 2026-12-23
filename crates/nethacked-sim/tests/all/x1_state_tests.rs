//! M6b X1: the new state of the level, the world and the dungeon.

use nethacked_core::engraving::{Engraving, EngravingMedium};
use nethacked_core::ActionAst;
use nethacked_data::ItemKindId;
use nethacked_dungeon::room::MAXNROFROOMS;
use nethacked_dungeon::{ExclusionZone, LevelFlags};
use nethacked_sim::dungeon::DungeonDef;
use nethacked_sim::splev::Achieveo;
use nethacked_sim::world::SimulationWorld;
use nethacked_types::{Coord, LevelRegionType, Tile, COLNO, ROWNO};

fn reload(w: &SimulationWorld) -> SimulationWorld {
    let json = w.to_save_json().expect("serialize");
    serde_json::from_str(&json).expect("deserialize")
}

fn tiles(w: &SimulationWorld) -> Vec<Tile> {
    let at = |i| Coord {
        x: i % COLNO,
        y: i / COLNO,
    };
    (0..COLNO * ROWNO)
        .map(|i| w.level.get_tile(at(i)).clone())
        .collect()
}

fn three_true(f: &LevelFlags) -> bool {
    f.rndmongen && f.deathdrops && f.hero_memory
}

#[test]
fn a_new_level_and_one_loaded_without_flags_answer_true() {
    let w = SimulationWorld::new_with_seed(5);
    assert!(three_true(&w.level.flags));
    assert!(three_true(&serde_json::from_str("{}").unwrap()));
}

#[test]
fn the_new_fields_survive_a_save_and_a_clone() {
    let mut w = SimulationWorld::new_with_seed(5);
    let here = Coord { x: 10, y: 10 };
    let flags = &mut w.level.flags;
    (flags.is_maze_lev, flags.corrmaze, flags.noautosearch) = (true, true, true);
    (flags.fumaroles, flags.stormy, flags.premapped) = (true, true, true);
    (flags.wizard_bones, flags.nommap, flags.stasis_until) = (true, true, 9);
    (flags.rndmongen, flags.deathdrops, flags.hero_memory) = (false, false, false);
    w.level.set_seenv(here, 0x81);
    w.level.set_wall_info(here, 0x0a);
    w.level.exclusion_zones.push(ExclusionZone {
        zonetype: LevelRegionType::Tele,
        lx: 1,
        ly: 2,
        hx: 3,
        hy: 4,
    });
    let mut elbereth = Engraving::new("Elbereth", EngravingMedium::Dust(3));
    (elbereth.guardobjects, elbereth.nowipeout) = (true, true);
    assert_eq!(elbereth.smudge(), Some(elbereth.clone()));
    w.level.set_engraving(here, elbereth.clone());
    w.lev_message = Some("You feel a strange vibration.".into());
    w.achieveo = Achieveo {
        mines_prize_oid: 7,
        mines_prize_otyp: Some(ItemKindId::DAGGER),
        soko_prize_oid: 8,
        soko_prize_otyp: Some(ItemKindId::DAGGER),
    };
    w.dungeon.dungeons.push(DungeonDef {
        dname: "The Dungeons of Doom".into(),
        num_dunlevs: 25,
        ..DungeonDef::default()
    });
    let (flags, zones) = (w.level.flags.clone(), w.level.exclusion_zones.clone());
    let squares = tiles(&w);
    w.making_mut().xstart = 3;

    let copy = w.clone();
    assert_eq!(copy.to_save_json().unwrap(), w.to_save_json().unwrap());
    assert_eq!(copy.making, w.making);
    let back = reload(&w);
    assert_eq!(back.level.flags, flags);
    assert_eq!(back.level.exclusion_zones, zones);
    assert_eq!(back.level.seenv(here), 0x81);
    assert_eq!(back.level.wall_info(here), 0x0a);
    assert_eq!(back.level.get_engraving(here), Some(&elbereth));
    assert_eq!(back.lev_message, w.lev_message);
    assert_eq!(back.achieveo, w.achieveo);
    assert_eq!(back.dungeon, w.dungeon);
    assert_eq!(tiles(&back), squares);
    assert!(
        back.making.is_none(),
        "the level in the making is not saved"
    );
}

#[test]
fn a_subroom_answers_the_same_after_the_hero_left_and_came_back() {
    let mut w = SimulationWorld::new_with_seed(5);
    let rect = w.level.rooms[0].rect;
    let at = (rect.x1, rect.y1, rect.x2, rect.y2);
    let ints = |v| i32::try_from(v).expect("a column or a row");
    let at = (ints(at.0), ints(at.1), ints(at.2), ints(at.3));
    w.add_subroom(0, at, true, 0, true);
    let idx = MAXNROFROOMS + 1;
    let room = *w.level.room(idx).expect("the subroom");
    let here = w.hero_coord();
    w.level.set_tile(here, Tile::Stairs { up: false });
    let depth = w.depth;
    w.step_player_action(ActionAst::Descend);
    assert_ne!(w.depth, depth);
    w.step_player_action(ActionAst::Ascend);
    assert_eq!(w.depth, depth);
    assert_eq!(w.level.room(idx), Some(&room));
    let back = reload(&w);
    assert_eq!(back.level.room(idx), Some(&room));
}
