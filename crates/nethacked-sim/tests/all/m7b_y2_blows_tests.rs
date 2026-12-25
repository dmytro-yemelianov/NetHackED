//! Card Y2 of M7b: a digging ray from a pit, and the blows of what is thrown
//! and kicked (GR30-8, 9 and 14), where no trace goes.

use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::sight::UTrapType;
use nethacked_sim::{ActionAst, Buc, SimulationWorld};
use nethacked_types::{Direction, Skill, SkillLevel, Tile, TrapRecord, TrapType, TrapVl};

#[path = "support/aim.rs"]
mod aim;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::y1_form_tests::in_form;
use crate::y1_form_tests::pack_hero::{act, carry_spe, hero, index};
use walk::{at, drop_at, spawn};

/// Zaps `kind` from her pack to the east.
pub fn zap_east(w: &mut SimulationWorld, kind: K) -> Vec<String> {
    let wand = carry_spe(w, kind, Buc::Uncursed, 4);
    let zap = ActionAst::ZapSelectedWand {
        item_index: index(w, wand) as u32,
        expected_item: Some(wand),
        dir: Direction::East,
        energy: 12,
    };
    act(w, zap)
}

// C: dig.c zap_dig, flow_x and flow_y: the square before the liquid
#[test]
fn a_flood_past_a_joined_pit_fills_them_all() {
    let mut flooded = 0;
    for seed in 0..12 {
        let mut w = hero();
        for (x, joins) in [(10, 1 << 4), (11, 1)] {
            let mut pit = TrapRecord::new(TrapType::Pit, at(x, 5));
            (pit.tseen, pit.vl) = (true, TrapVl::Conjoined(joins));
            w.level.traps.insert(at(x, 5), pit);
        }
        w.level.set_tile(at(13, 5), Tile::Moat);
        (w.plight.utrap, w.plight.utraptype) = (5, UTrapType::Pit);
        one_hero::dice(&mut w, seed);
        zap_east(&mut w, K::WAN_DIGGING);
        if *w.level.get_tile(at(12, 5)) == Tile::Moat {
            flooded += 1;
            for x in [10, 11] {
                assert_eq!(*w.level.get_tile(at(x, 5)), Tile::Moat, "seed {seed}, {x}");
            }
        }
    }
    assert!(flooded > 0);
}

/// human in the form of `pm`.
fn daggers_that_hit(pm: M, ac: i32) -> usize {
    let hits = |seed: &u64| {
        let mut w = in_form(pm, (40, 40));
        let orc = spawn(&mut w, M::HILL_ORC, at(11, 5));
        w.arena.actors[orc].max_hp = 500;
        w.arena.actors[orc].hp = 500;
        aim::aim_at(&mut w, orc, ac);
        let dagger = carry_spe(&mut w, K::DAGGER, Buc::Uncursed, 0);
        one_hero::dice(&mut w, *seed);
        let item = index(&w, dagger);
        act(
            &mut w,
            ActionAst::Throw {
                item,
                count: None,
                shotlimit: None,
                dir: Some(Direction::East),
            },
        );
        w.arena.actors[orc].hp < 500
    };
    (0..60).filter(hits).count()
}

// C: dothrow.c thitmonst: maybe_polyd(mlevel, u.ulevel), maybe_polyd(is_elf, Race_if)
#[test]
fn a_form_throws_with_its_own_level_and_race() {
    let (elf, dwarf) = (M::WOODLAND_ELF, M::DWARF_LEADER); // both of level 4
    let (high, low) = (M::MASTER_MIND_FLAYER, M::GOBLIN);
    assert!(daggers_that_hit(high, -8) > daggers_that_hit(low, -8) + 20);
    assert!(daggers_that_hit(elf, -4) > daggers_that_hit(dwarf, -4));
}

// C: uhitm.c hmon_hitmon_dmg_recalc: weapon_type(skillwep) of what is kicked
#[test]
fn a_kicked_dagger_trains_the_dagger() {
    let mut hits = 0;
    for seed in 0..40 {
        let mut w = hero();
        for skill in [Skill::Dagger, Skill::LongSword] {
            w.hero.skills.skills.insert(skill, SkillLevel::Basic);
            w.hero.skills.advance.insert(skill, 0);
        }
        let sword = carry_spe(&mut w, K::LONG_SWORD, Buc::Uncursed, 0);
        let item = index(&w, sword);
        act(&mut w, ActionAst::Wield(item));
        drop_at(&mut w, at(11, 5), K::DAGGER);
        let ogre = spawn(&mut w, M::OGRE, at(12, 5));
        w.arena.actors[ogre].mon.msleeping = true;
        (w.arena.actors[ogre].hp, w.arena.actors[ogre].max_hp) = (90, 90);
        one_hero::dice(&mut w, seed);
        act(&mut w, ActionAst::Kick(at(11, 5)));
        assert_eq!(w.hero.skills.practice(Skill::LongSword), 0);
        hits += w.hero.skills.practice(Skill::Dagger);
    }
    assert!(hits > 0);
}
