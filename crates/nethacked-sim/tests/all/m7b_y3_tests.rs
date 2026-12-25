//! Card Y3 of M7b: the repairs of the final review (GR31).

use nethacked_core::Reply;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::question::PendingQuestion;
use nethacked_sim::{ActionAst, Attr, Buc, SimulationWorld, WornMask};
use nethacked_types::{Direction, DoorState, Tile};

#[path = "support/asked.rs"]
mod asked;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::shk_keeper_tests::{keeper_at_post, DOOR, POST};
use crate::y1_form_tests::pack_hero::{act, carry_spe, hero, index};
use asked::{answer, clock};
use walk::{at, spawn};

// C: artifact.c invoke_banish: `mtame = 0`
#[test]
fn a_tame_demon_who_withstands_the_banishing_is_a_pet_no_more() {
    let mut stayed = 0;
    for seed in 0..20 {
        let mut w = hero();
        let lord = spawn(&mut w, M::JUIBLEX, at(11, 5));
        (w.arena.actors[lord].tameness, w.arena.actors[lord].is_tame) = (10, true);
        w.role_id = Some(nethacked_data::RoleId::Priest);
        one_hero::dice(&mut w, seed);
        let bane = carry_spe(&mut w, K::ART_DEMONBANE, Buc::Uncursed, 0);
        let item = index(&w, bane);
        act(&mut w, ActionAst::Invoke(item));
        if let Some(m) = w.arena.actors.get(lord) {
            stayed += 1;
            assert!(!m.is_tame && m.tameness == 0 && !m.is_peaceful);
        }
    }
    assert!(stayed > 0, "one in two stays");
}

// C: artifact.c artifact_hit: `ignite_items(mdef->minvent)`
#[test]
fn a_fiery_blade_lights_the_lamp_of_its_victim() {
    let lit = (0..40).filter(|seed| {
        let mut w = hero();
        let ogre = spawn(&mut w, M::OGRE, at(11, 5));
        (w.arena.actors[ogre].hp, w.arena.actors[ogre].max_hp) = (400, 400);
        let lamp = walk::give(&mut w, ogre, K::OIL_LAMP);
        w.arena.items[lamp].obj.age = 1000;
        let sword = carry_spe(&mut w, K::ART_FIRE_BRAND, Buc::Uncursed, 0);
        w.setworn(Some(sword), WornMask::W_WEP);
        one_hero::dice(&mut w, *seed);
        act(&mut w, ActionAst::Move(Direction::East));
        w.arena.items[lamp].obj.lamplit
    });
    assert!((1..30).contains(&lit.count()), "one blow in four");
}

/// The hero with two moves of energy, and a new `kind` in her pack: at one
/// move a second charge would not show.
fn with_two_moves(kind: K) -> (SimulationWorld, usize, (u64, u32)) {
    let mut w = hero();
    let obj = carry_spe(&mut w, kind, Buc::Uncursed, 0);
    let item = index(&w, obj);
    w.scheduler.hero_energy = 24;
    let turn = w.scheduler.turn;
    (w, item, (turn, 24))
}

// C: eat.c use_tin_opener: ECMD_TIME, once
#[test]
fn a_tin_opened_with_an_opener_takes_one_move() {
    for (wielded, reply, left) in [
        (false, Reply::Yes, 12),
        (true, Reply::Yes, 12),
        (false, Reply::Quit, 12),
        (true, Reply::Quit, 24),
    ] {
        let (mut w, opener, (turn, _)) = with_two_moves(K::TIN_OPENER);
        carry_spe(&mut w, K::TIN, Buc::Uncursed, 0);
        if wielded {
            w.setworn(Some(w.invent()[opener]), WornMask::W_WEP);
        }
        act(&mut w, ActionAst::Apply(opener));
        assert_eq!(clock(&w), (turn, 24), "it waits for the answer");
        let reply = match reply {
            Reply::Yes => Reply::Text("b".into()),
            other => other,
        };
        let said = answer(&mut w, reply.clone());
        assert_eq!(clock(&w), (turn, left), "{wielded} {reply:?} {said:?}");
    }
}

// C: artifact.c invoke_storm_spell: ECMD_TIME
#[test]
fn a_storm_of_a_brand_takes_one_move() {
    for kind in [K::ART_FIRE_BRAND, K::ART_FROST_BRAND] {
        for reply in [Reply::Position(at(12, 3)), Reply::Quit] {
            let (mut w, sword, (turn, energy)) = with_two_moves(kind);
            act(&mut w, ActionAst::Invoke(sword));
            assert!(w.pending.is_some());
            assert_eq!(clock(&w), (turn, energy));
            let said = answer(&mut w, reply);
            assert_eq!(clock(&w), (turn, 12), "{said:?}");
        }
    }
}

// C: apply.c doapply, artifact.c arti_invoke: use_crystal_ball gives ECMD_TIME
#[test]
fn a_crystal_ball_takes_a_move_even_if_she_looks_for_nothing() {
    for use_it in [ActionAst::Apply, ActionAst::Invoke] {
        let (mut w, ball, (turn, energy)) = with_two_moves(K::CRYSTAL_BALL);
        act(&mut w, use_it(ball));
        assert_eq!(clock(&w), (turn, energy));
        let said = answer(&mut w, Reply::Quit);
        assert_eq!(said, ["Never mind."]);
        assert_eq!(clock(&w), (turn, 12));
    }
}

/// The energy that the open question keeps.
fn kept(w: &SimulationWorld) -> Option<u32> {
    match &w.pending {
        Some(PendingQuestion::Magic(q)) => Some(q.spent),
        _ => None,
    }
}

#[test]
fn the_map_a_crystal_ball_shows_keeps_its_one_move() {
    let (mut w, ball, _) = with_two_moves(K::CRYSTAL_BALL);
    let id = w.invent()[ball];
    w.arena.items[id].enchantment = 5;
    walk::set_trap(&mut w, at(8, 3), nethacked_types::TrapType::Pit);
    w.progress.attr_base[Attr::Int.index()] = 25;
    act(&mut w, ActionAst::Apply(ball));
    let said = answer(&mut w, Reply::Text("^".into()));
    assert_eq!(kept(&w), Some(12), "{said:?}");
}

// C: dig.c use_pick_axe2: ECMD_TIME after `do_attack`
#[test]
fn a_pick_swung_at_a_peaceful_dwarf_takes_one_move() {
    let (mut w, pick, (turn, energy)) = with_two_moves(K::PICK_AXE);
    w.setworn(Some(w.invent()[pick]), WornMask::W_WEP);
    let dwarf = spawn(&mut w, M::DWARF, at(11, 5));
    w.arena.actors[dwarf].is_peaceful = true;
    (w.arena.actors[dwarf].hp, w.arena.actors[dwarf].max_hp) = (400, 400);
    act(&mut w, ActionAst::Apply(pick));
    let said = answer(&mut w, Reply::Text("l".into()));
    assert!(
        matches!(&w.pending, Some(PendingQuestion::Attack(q)) if q.spent == 12),
        "{said:?}"
    );
    assert_eq!(clock(&w), (turn, energy));
    let said = answer(&mut w, Reply::Yes);
    assert_eq!(clock(&w), (turn, 12), "{said:?}");
}

// C: music.c do_improvisation, zap.c dobuzz: pay_for_damage asks inside the command
#[test]
fn a_fire_horn_that_burns_the_shop_door_takes_one_move() {
    let (mut w, shk) = keeper_at_post();
    let hero = w.player_id;
    (w.arena.actors[hero].coord, w.arena.actors[shk].coord) = (POST, at(22, 5));
    let door = Tile::Door {
        state: DoorState::Closed,
        trapped: false,
    };
    w.level.set_tile(DOOR, door);
    let horn = carry_spe(&mut w, K::FIRE_HORN, Buc::Uncursed, 5);
    (w.player_gold, w.scheduler.hero_energy) = (1000, 24);
    let (horn, turn) = (index(&w, horn), w.scheduler.turn);
    act(&mut w, ActionAst::Apply(horn));
    act(&mut w, ActionAst::Answer(Reply::Yes)); // Improvise?
    let said = answer(&mut w, Reply::Text("j".into()));
    let asked = matches!(&w.pending, Some(PendingQuestion::PayDamage(q)) if q.spent == 12);
    assert!(asked, "{said:?}");
    assert_eq!(clock(&w), (turn, 24));
    let said = answer(&mut w, Reply::Yes);
    assert_eq!(clock(&w), (turn, 12), "{said:?}");
}

// C: eat.c doeat: ECMD_OK after a no to `edibility_prompts`, else the meal's move
#[test]
fn a_warned_meal_takes_one_move_and_a_refused_one_none() {
    for (reply, left) in [(Reply::Yes, 12), (Reply::No, 24)] {
        let (mut w, food, (turn, energy)) = with_two_moves(K::APPLE);
        let id = w.invent()[food];
        w.arena.items[id].erosion = 1; // C orotten
        w.hero.uedibility = true;
        act(&mut w, ActionAst::Eat(food));
        assert!(w.pending.is_some());
        assert_eq!(clock(&w), (turn, energy));
        let said = answer(&mut w, reply);
        assert_eq!(clock(&w), (turn, left), "{said:?}");
    }
}
