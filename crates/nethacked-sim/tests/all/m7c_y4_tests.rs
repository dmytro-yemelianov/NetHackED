//! Card Y4 of M7c: what its final review found.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_sim::{ActionAst, Buc, SimulationWorld};
use nethacked_types::{Coord, Direction, MountState, Tile};

#[path = "support/asked.rs"]
mod asked;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::y1_form_tests::pack_hero::{act, carry_spe, hero, index, lines};
use asked::answer;
use walk::{at, drop_at, grant, spawn};

fn has(said: &[String], line: &str) -> bool {
    said.iter().any(|l| l == line)
}

// C: hack.c domove_core, domove_attackmon_at
#[test]
fn a_displacer_beast_swaps_places_with_who_fights_toward_it() {
    let mut swaps = 0;
    for seed in 0..20 {
        let mut w = hero();
        let beast = spawn(&mut w, M::DISPLACER_BEAST, at(11, 5));
        w.arena.actors[beast].hp = 500;
        let m = &mut w.arena.actors[beast].mon;
        (m.mux, m.muy) = (10, 5);
        one_hero::dice(&mut w, seed);
        let said = act(&mut w, ActionAst::MeleeAttack(at(11, 5)));
        if has(&said, "The displacer beast swaps places with you...") {
            swaps += 1;
            assert_eq!(w.hero_coord(), at(11, 5));
            assert_eq!(w.arena.actors[beast].hp, 500);
        } else {
            assert_eq!(w.hero_coord(), at(10, 5));
        }
    }
    assert!((4..=16).contains(&swaps), "one in two: {swaps}");
}

// C: monmove.c m_move, noteleport_level
#[test]
fn a_unicorn_held_by_stasis_keeps_out_of_line() {
    let mut w = hero();
    let from = at(12, 6);
    let unicorn = spawn(&mut w, M::GRAY_UNICORN, from);
    w.level.flags.stasis_until = w.scheduler.turn as i64 + 5;
    for _ in 0..60 {
        w.arena.actors[unicorn].coord = from;
        w.mon_track_clear(unicorn);
        let m = &mut w.arena.actors[unicorn].mon;
        (m.mux, m.muy) = (10, 5);
        w.m_move(unicorn, false, &mut Vec::new());
        let c = w.arena.actors[unicorn].coord;
        let (dx, dy) = (c.x.abs_diff(10), c.y.abs_diff(5));
        assert!(dx != 0 && dy != 0 && dx != dy, "{c:?}");
    }
}

// C: timeout.c stoned_dialogue; do.c heal_legs
#[test]
fn turning_to_stone_heals_her_own_legs_not_her_steeds() {
    for riding in [false, true] {
        let mut w = hero();
        if riding {
            let steed_id = spawn(&mut w, M::PONY, at(10, 5));
            w.tamedog(steed_id, None, false, &mut Vec::new());
            w.hero.mount = Some(MountState { steed_id });
        }
        w.hero_props.get_mut(Prop::WoundedLegs).intrinsic = 40;
        grant(&mut w, Prop::WoundedLegs);
        w.make_stoned(4, None, 0, None, &mut Vec::new());
        while w.stoned_left() > 2 {
            w.step_menu_requested(ActionAst::Wait);
        }
        let hurt = w.hero_props.get(Prop::WoundedLegs).intrinsic != 0;
        assert_eq!(hurt, riding);
    }
}

/// She fights with a long sword and `second`, which is not cursed yet.
fn two_swords(w: &mut SimulationWorld) -> ItemId {
    let long = carry_spe(w, K::LONG_SWORD, Buc::Uncursed, 0);
    let second = carry_spe(w, K::SHORT_SWORD, Buc::Uncursed, 0);
    w.setworn(Some(long), WornMask::W_WEP);
    w.set_uswapwep(Some(second));
    w.set_twoweap(true);
    second
}

fn dropped(w: &SimulationWorld, second: ItemId, said: &[String]) -> bool {
    let cursed = w.arena.items[second].buc == Buc::Cursed;
    let floor = matches!(w.arena.items[second].location, ItemLocation::Floor(_));
    let line = said
        .iter()
        .any(|l| l.contains("short sword") && l.contains("your"));
    assert_eq!(cursed, floor, "{said:?}");
    assert!(!cursed || (line && w.uswapwep().is_none() && !w.worn().twoweap()));
    cursed
}

// C: mkobj.c curse; potion.c H2Opotion_dip; read.c seffect_remove_curse; fountain.c dipfountain
#[test]
fn whatever_curses_the_second_weapon_makes_her_drop_it() {
    let mut w = hero();
    let second = two_swords(&mut w);
    let potion = carry_spe(&mut w, K::POT_WATER, Buc::Cursed, 0);
    let (item_index, potion) = (Some(index(&w, second)), Some(index(&w, potion)));
    let said = act(&mut w, ActionAst::Dip { item_index, potion });
    assert!(dropped(&w, second, &said), "{said:?}");

    let (mut by_scroll, mut by_fountain) = (0, 0);
    for seed in 0..150 {
        let mut w = hero();
        let second = two_swords(&mut w);
        let scroll = carry_spe(&mut w, K::SCR_REMOVE_CURSE, Buc::Uncursed, 0);
        w.make_confused(50, false, &mut Vec::new());
        one_hero::dice(&mut w, seed);
        let item = index(&w, scroll);
        let said = act(&mut w, ActionAst::Read(item));
        by_scroll += usize::from(dropped(&w, second, &said));

        let mut w = hero();
        let here = w.hero_coord();
        let (looted, warned, blessed) = (false, false, false);
        let fountain = Tile::Fountain {
            looted,
            warned,
            blessed,
        };
        w.level.set_tile(here, fountain);
        let second = two_swords(&mut w);
        one_hero::dice(&mut w, seed);
        let item_index = Some(index(&w, second));
        let potion = None;
        act(&mut w, ActionAst::Dip { item_index, potion });
        let said = answer(&mut w, Reply::Yes);
        by_fountain += usize::from(dropped(&w, second, &said));
    }
    assert!(
        by_scroll > 0 && by_fountain > 0,
        "{by_scroll} {by_fountain}"
    );
}

/// A glob of black pudding at `c`.
fn glob(w: &mut SimulationWorld, c: Coord) -> ItemId {
    let id = drop_at(w, c, K::GLOB_OF_BLACK_PUDDING);
    let item = &mut w.arena.items[id];
    (item.weight, item.quantity) = (20, 1);
    id
}

const SLOSH: &str = "You hear a faint sloshing sound.";

// C: mkobj.c add_to_container, pudding_merge_message
#[test]
fn globs_that_melt_in_a_sack_are_heard_when_they_were_not_seen() {
    for blind in [false, true] {
        let mut w = hero();
        let here = w.hero_coord();
        let sack = carry_spe(&mut w, K::SACK, Buc::Uncursed, 0);
        let kept = glob(&mut w, here);
        w.arena.set_location(kept, ItemLocation::InContainer(sack));
        let second = glob(&mut w, here);
        w.arena
            .set_location(second, ItemLocation::CarriedBy(w.player_id));
        if blind {
            w.make_blinded(50, false, &mut Vec::new());
        }
        let put = ActionAst::PutInContainer {
            item_index: index(&w, second),
            container_index: index(&w, sack),
        };
        let said = act(&mut w, put);
        assert_eq!(w.arena.items_in_container(sack), [kept]);
        assert_eq!(has(&said, SLOSH), blind, "{said:?}");
    }
}

// C: mkobj.c pudding_merge_message: `cansee(otmp->ox, otmp->oy)`
#[test]
fn a_monster_seen_with_two_globs_makes_no_sound() {
    for (seen, x) in [(true, 11), (false, 30)] {
        let mut w = hero();
        let ooze = spawn(&mut w, M::HILL_ORC, at(11, 5));
        let kept = glob(&mut w, at(x, 5));
        w.arena.set_location(kept, ItemLocation::CarriedBy(ooze));
        let second = glob(&mut w, at(x, 5));
        w.arena.set_location(second, ItemLocation::Limbo);
        let mut events = Vec::new();
        w.add_to_minv(ooze, second, &mut events);
        assert_eq!(has(&lines(&events), SLOSH), !seen);
    }
}

fn way(w: &SimulationWorld) -> (i8, i8, i8) {
    (w.plight.udx, w.plight.udy, w.plight.udz)
}

// C: dothrow.c throwit; do.c dodown; sounds.c dochat
#[test]
fn a_command_leaves_the_way_it_went() {
    let mut w = hero();
    act(&mut w, ActionAst::Chat(Direction::West));
    assert_eq!(way(&w), (-1, 0, 0));
    act(&mut w, ActionAst::Descend);
    assert_eq!(way(&w), (0, 0, 1));
    let dagger = carry_spe(&mut w, K::DAGGER, Buc::Uncursed, 0);
    let throw = |item| ActionAst::Throw {
        item,
        count: None,
        shotlimit: None,
        dir: Some(Direction::North),
    };
    let item = index(&w, dagger);
    act(&mut w, throw(item));
    assert_eq!(way(&w), (0, -1, 0));

    // a cursed one slips now and then, and goes its own way
    let slipped = (0..80).filter(|&seed| {
        let mut w = hero();
        let dagger = carry_spe(&mut w, K::DAGGER, Buc::Cursed, 0);
        one_hero::dice(&mut w, seed);
        let item = index(&w, dagger);
        let said = act(&mut w, throw(item));
        said.iter().any(|l| l.contains("slips")) && way(&w) != (0, -1, 0)
    });
    assert!(slipped.count() > 0);
}

// C: timeout.c slip_or_trip; hack.c confdir
#[test]
fn a_slip_on_the_ice_turns_her_way() {
    let mut base = hero();
    for (x, y) in (8..=12).flat_map(|x| (3..=7).map(move |y| (x, y))) {
        let ice = Tile::Ice { was_moat: false };
        base.level.set_tile(at(x, y), ice);
    }
    base.hero_props.get_mut(Prop::Fumbling).intrinsic = FROMOUTSIDE | 1;
    let mut turned = 0;
    for seed in 0..200 {
        let mut w = base.clone();
        one_hero::dice(&mut w, seed);
        act(&mut w, ActionAst::Move(Direction::East));
        let slid = (w.hero_coord().x as i8 - 11, w.hero_coord().y as i8 - 5);
        if slid != (0, 0) {
            turned += usize::from(slid != (1, 0));
            assert_eq!(way(&w), (slid.0, slid.1, 0));
        }
    }
    assert!(turned > 0);
}
