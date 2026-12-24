//! Card Y2 of M7a: what the review of gate 1 found in the ports of revival,
//! engraving, potions, spells and jumping (GR28-8 to GR28-17), where no trace
//! goes. The wish of an engraving wand is in `engrave_tests`.

use nethacked_arena::{ActorId, ActorSpecies, ItemId};
use nethacked_core::inventory::EncumbranceTier;
use nethacked_core::Reply;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, RoleId};
use nethacked_sim::oracle::TapeMiss;
use nethacked_sim::spell::{Spell, KEEN};
use nethacked_sim::{ActionAst, Buc, SimulationWorld};
use nethacked_types::{Direction, Skill, SkillLevel, TrapType};

use crate::elements_tests::draw;
use crate::shk_keeper_tests::{keeper, world_where};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[allow(dead_code)]
#[path = "support/pack_hero.rs"]
mod pack_hero;
#[path = "support/walk.rs"]
mod walk;

use pack_hero::{act, carry_spe};
use walk::{at, grant, room, set_trap, spawn};

/// Zaps `kind` from her pack towards `dir`.
fn zap(w: &mut SimulationWorld, kind: K, dir: Direction) -> Vec<String> {
    let wand = carry_spe(w, kind, Buc::Uncursed, 5);
    let item_index = w.invent().iter().position(|&o| o == wand).unwrap() as u32;
    let (expected_item, energy) = (None, 0);
    let zap = ActionAst::ZapSelectedWand {
        item_index,
        expected_item,
        dir,
        energy,
    };
    act(w, zap)
}

/// `mon` dies and leaves its corpse with its traits.
fn dies(w: &mut SimulationWorld, mon: ActorId) -> ItemId {
    let mut events = Vec::new();
    w.mondead(mon, &mut events);
    let corpse = w.make_corpse(mon, &mut events).expect("a corpse");
    assert!(w.arena.items[corpse].saved_monster_traits.is_some());
    corpse
}

/// A tame `species` east of her that died and came back from its corpse.
fn killed_and_revived(species: M) -> (SimulationWorld, ActorId) {
    let mut w = room();
    let there = at(22, 10);
    let mon = spawn(&mut w, species, there);
    w.arena.actors[mon].max_hp = 40;
    w.tamedog(mon, None, false, &mut Vec::new());
    assert!(w.arena.actors[mon].tameness > 0, "tame ones keep traits");
    dies(&mut w, mon);
    zap(&mut w, K::WAN_UNDEAD_TURNING, Direction::East);
    let pid = w.player_id;
    let new = w.fmon().into_iter().find(|&m| m != pid && m != mon);
    let new = new.expect("it lives again");
    assert!(w.arena.actors[new].mon.mrevived);
    (w, new)
}

// C: zap.c montraits; mon.c replmon; shk.c replshk
#[test]
fn a_revived_shopkeeper_keeps_his_shop_and_its_bill() {
    // she stands on one of his goods
    let mut w = world_where("shop-general", |w| {
        let here = w.hero_coord();
        !w.arena.items_at_floor(here).is_empty() && w.clone().costly_spot(here)
    });
    let (shk, here) = (keeper(&w), w.hero_coord());
    let ware = w.arena.items_at_floor(here)[0];
    let shoproom = w.arena.actors[shk].mon.eshk.as_ref().unwrap().shoproom as u8;
    let free = |d: &Direction| w.actor_at(here.step(*d).unwrap()).is_none();
    let dir = Direction::all_compass().into_iter().find(free).unwrap();
    w.arena.actors[shk].coord = here.step(dir).unwrap();
    dies(&mut w, shk);
    assert_eq!(w.shop_keeper(shoproom), None, "C shkgone");
    let said = zap(&mut w, K::WAN_UNDEAD_TURNING, dir);
    let back = |m: &ActorId| w.arena.actors[*m].mon.mrevived;
    let new = w.fmon().into_iter().find(back);
    let new = new.unwrap_or_else(|| panic!("he lives again: {said:?}"));
    assert_eq!(w.shop_keeper(shoproom), Some(new));
    // C shkgone took his shop out of u.ushops; her next step puts it back
    w.move_update(false);
    let said = act(&mut w, ActionAst::PickUp);
    assert!(w.arena.items[ware].obj.unpaid, "{said:?}");
}

// C: zap.c montraits, mon.c restore_cham: a mimicked shape is taken again
#[test]
fn a_revived_shapechanger_changes_its_shape_again() {
    let (w, new) = killed_and_revived(M::CHAMELEON);
    assert_eq!(
        w.arena.actors[new].mon.cham,
        Some(ActorSpecies::Vanilla("CHAMELEON".into()))
    );
}

// C: zap.c montraits, mtmp2->wormno = mtmp->wormno
#[test]
fn a_revived_long_worm_has_its_slot_and_grows_a_tail() {
    let (mut w, new) = killed_and_revived(M::LONG_WORM);
    let n = usize::from(w.arena.actors[new].mon.wormno);
    assert_ne!(n, 0);
    let taken = w.worms.segments.iter().filter(|s| !s.is_empty()).count();
    assert_eq!(taken, 1, "no slot is lost");
    for _ in 0..20 {
        w.worm_move(new);
    }
    assert!(w.worms.segments[n].len() > 1, "{:?}", w.worms.segments[n]);
}

// C: potion.c hold_potion: the cap is taken before obj_extract_self
#[test]
fn a_potion_the_horn_changes_stays_in_a_strained_pack() {
    let mut w = pack_hero::hero();
    let horn = carry_spe(&mut w, K::UNICORN_HORN, Buc::Uncursed, 0);
    let potion = carry_spe(&mut w, K::POT_CONFUSION, Buc::Uncursed, 0);
    // a load until the potion alone makes her Strained
    let load = carry_spe(&mut w, K::IRON_CHAIN, Buc::Uncursed, 0);
    let strained = EncumbranceTier::Strained;
    while w.hero_encumbrance() < strained {
        w.arena.items[load].weight += 1;
    }
    let (item, into) = (pack_hero::index(&w, horn), pack_hero::index(&w, potion));
    let (item_index, potion) = (Some(item), Some(into));
    act(&mut w, ActionAst::Dip { item_index, potion });
    let water = |id: &ItemId| w.otyp(*id) == Some(K::POT_WATER);
    assert!(w.invent().iter().any(water), "it was not dropped");
    assert_eq!(w.hero_encumbrance(), strained);
}

/// The first draws `item` costs her to wear, each answered with its highest.
fn draws_of_wearing(w: &SimulationWorld, item: usize) -> Vec<String> {
    let (mut tape, mut seen) = (Vec::new(), Vec::new());
    for _ in 0..12 {
        let mut w = w.clone();
        w.attach_soft_tape(tape.clone());
        let wears = || act(&mut w, ActionAst::Wear(item));
        let Err(miss) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(wears)) else {
            break;
        };
        let miss = miss.downcast::<TapeMiss>().expect("a draw").rust;
        let call = miss.split(" at ").next().unwrap().to_string();
        let (name, sides) = call.trim_end_matches(')').split_once('(').unwrap();
        let sides: i64 = sides.parse().expect("one argument");
        let top = sides - i64::from(name == "rn2");
        tape.push(draw(name, &[sides], top));
        seen.push(call);
    }
    seen
}

// C: attrib.c uchangealign: Is_astralevel() || rn2(50) < u.ualign.abuse
#[test]
fn the_helm_draws_no_number_for_the_furies_on_the_astral_plane() {
    let mut w = pack_hero::hero();
    let helm = carry_spe(&mut w, K::HELM_OF_OPPOSITE_ALIGNMENT, Buc::Cursed, 0);
    let item = pack_hero::index(&w, helm);
    let elsewhere = draws_of_wearing(&w, item);
    w.dungeon.topology.astral_level = w.u_uz();
    let on_the_plane = draws_of_wearing(&w, item);
    let furies = |draws: &[String]| draws.iter().any(|d| d == "rn2(50)");
    // both have the rn1(2, 3) of her confusion
    assert!(
        on_the_plane.iter().any(|d| d == "rn2(2)"),
        "{on_the_plane:?}"
    );
    assert_eq!((furies(&elsewhere), furies(&on_the_plane)), (true, false));
}

// C: dothrow.c hurtle_step goes on where drag_ball returns FALSE
#[test]
fn the_ball_jerks_her_but_does_not_end_her_jump() {
    let mut w = room();
    let scroll = carry_spe(&mut w, K::SCR_PUNISHMENT, Buc::Uncursed, 0);
    let scroll = pack_hero::index(&w, scroll);
    act(&mut w, ActionAst::Read(scroll));
    assert!(w.punished());
    // the chain comes to lie over the pit at her second square
    set_trap(&mut w, at(21, 10), TrapType::Pit);
    grant(&mut w, Prop::Jumping);
    act(&mut w, ActionAst::Jump);
    let said = act(&mut w, ActionAst::Answer(Reply::Position(at(23, 10))));
    let jerked = |l: &String| l.contains("jerked back by the iron ball");
    assert!(said.iter().any(jerked), "{said:?}");
    assert_eq!(w.hero_coord(), at(23, 10), "{said:?}");
}

/// A skilled wizard at (10, 6) who knows a ball of fire and a force bolt.
fn skilled() -> SimulationWorld {
    let mut w = room();
    walk::put_hero(&mut w, at(10, 6));
    w.role_id = Some(RoleId::Wizard);
    (w.player_pw, w.player_max_pw) = (100, 100);
    let pid = w.player_id;
    let hero = &mut w.arena.actors[pid];
    (hero.hp, hero.max_hp, hero.level) = (500, 500, 14);
    let attack = Skill::AttackSpell;
    w.hero.skills.skills.insert(attack, SkillLevel::Skilled);
    let known = [(K::SPE_FIREBALL, 4), (K::SPE_FORCE_BOLT, 1)];
    let spell = |(sp_id, sp_lev)| Spell {
        sp_id,
        sp_lev,
        sp_know: KEEN,
    };
    w.spells.spl_book = known.into_iter().map(spell).collect();
    w
}

// C: spell.c throwspell and spelleffects leave the last blast in u.dx, u.dy
#[test]
fn a_cancelled_direction_after_a_ball_of_fire_is_its_last_square() {
    let mut w = skilled();
    // she faces east first
    act(&mut w, ActionAst::Move(Direction::East));
    let u = w.hero_coord();
    let said = act(
        &mut w,
        ActionAst::CastAt {
            spell_index: 0,
            at: at(u.x + 2, u.y - 1),
        },
    );
    let mut foe = |x, y| {
        let mon = spawn(&mut w, M::LICHEN, at(x, y));
        let m = &mut w.arena.actors[mon];
        (m.hp, m.max_hp, m.mon.mcanmove, m.mon.mfrozen) = (200, 200, false, 100);
        mon
    };
    let east = foe(u.x + 1, u.y);
    let far: Vec<_> = (0..9)
        .map(|i| foe(2 * u.x + 1 + i % 3, 2 * u.y - 2 + i / 3))
        .collect();
    act(&mut w, ActionAst::CastAsk(1));
    let said = act(&mut w, ActionAst::Answer(Reply::Quit));
    assert!(
        said.iter().any(|l| l == "The magical energy is released!"),
        "{said:?}"
    );
    let hurt = |m: ActorId| w.arena.actors[m].hp < 200;
    assert!(!hurt(east), "{said:?}");
    assert_eq!(far.into_iter().filter(|&m| hurt(m)).count(), 1, "{said:?}");
}

// C: spell.c throwspell clears u.dx and u.dy alone inside an engulfer
#[test]
fn a_ball_of_fire_cut_short_strikes_her_only_without_an_old_way_down() {
    for (udz, burns) in [(0, true), (1, false)] {
        let mut w = skilled();
        let u = w.hero_coord();
        let holder = spawn(&mut w, M::OCHRE_JELLY, u);
        (w.plight.ustuck, w.plight.uswallow, w.plight.uswldtim) = (Some(holder), true, 50);
        w.arena.actors[holder].mon.mcanmove = false;
        w.arena.actors[holder].mon.mfrozen = 100;
        w.plight.udz = udz;
        let said = act(
            &mut w,
            ActionAst::CastAt {
                spell_index: 0,
                at: u,
            },
        );
        assert!(said.iter().any(|l| l.contains("cut short")), "{said:?}");
        let hp = w.arena.actors[w.player_id].hp;
        assert_eq!(hp < 500, burns, "{hp} {said:?}");
    }
}
