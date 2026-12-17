//! F54: the rings of increase accuracy and damage at C's read sites, put on
//! through `doputon` (`Ring_on`): `u.uhitinc` in uhitm.c:376
//! `find_roll_to_hit` and dothrow.c:2036 `thitmonst`; `u.udaminc` in
//! uhitm.c:1450 `hmon_hitmon_dmg_recalc` (melee and thrown hits) and
//! dothrow.c:1377 `toss_up`.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{
    create_item_record, create_monster_record, CharacterConfig, ItemKindId as K, MonsterSpeciesId,
    RoleId, WornMask,
};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Buc, Coord, Direction, Locale, RingHand, Skill, SkillLevel, Tile};
use rand::SeedableRng;

#[path = "support/aim.rs"]
mod aim;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const HERE: Coord = Coord::new_unchecked(10, 5);
const EAST: Coord = Coord::new_unchecked(11, 5);

/// A Valkyrie at (10,5), alone, with nothing carried or worn, St and Dx
/// 10 (no Str damage bonus), Luck 0, 5000 HP, Basic in bare hands and
/// dagger (no skill to-hit or damage bonus but bare hands' +1), in a lit
/// room.
fn hero() -> SimulationWorld {
    let config = CharacterConfig {
        role: RoleId::Valkyrie,
        ..CharacterConfig::default()
    };
    let mut w = one_hero::with(3, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, nethacked_sim::ALL_WORN);
    let gone: Vec<_> = w.arena.items.iter().map(|(id, _)| id).collect();
    for id in gone.into_iter().rev() {
        w.arena.destroy_item(id);
    }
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
    w.hero
        .skills
        .skills
        .insert(Skill::BareHanded, SkillLevel::Basic);
    w.hero
        .skills
        .skills
        .insert(Skill::Dagger, SkillLevel::Basic);
    w
}

fn carry(w: &mut SimulationWorld, kind: K, spe: i8) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let mut item = create_item_record(kind, at, Buc::Uncursed);
    item.enchantment = spe;
    w.arena.spawn_item(item)
}

fn index(w: &SimulationWorld, id: ItemId) -> usize {
    let carried = w.arena.items_carried_by(w.player_id);
    carried.iter().position(|c| *c == id).unwrap()
}

/// Puts on a new `kind` of `spe` through `P` (C `doputon` -> `Ring_on`).
fn wear_ring(w: &mut SimulationWorld, kind: K, spe: i8, hand: RingHand) {
    let ring = carry(w, kind, spe);
    let item = index(w, ring);
    w.step_player_action(ActionAst::PutOn {
        item,
        hand: Some(hand),
    });
    assert!(
        w.owornmask(ring).intersects(WornMask::W_RING),
        "{kind:?} on"
    );
}

/// A straw golem east of the hero that never moves, with `ac`.
fn target(w: &mut SimulationWorld, ac: i32) -> ActorId {
    let mut rng = rand::rngs::StdRng::seed_from_u64(0);
    let mut mon = create_monster_record(MonsterSpeciesId::STRAW_GOLEM, EAST, &mut rng);
    (mon.speed, mon.hp, mon.max_hp) = (0, 1000, 1000);
    let id = w.arena.spawn_actor(mon);
    aim::aim_at(w, id, ac);
    id
}

/// The hero's attack on `mon` in `events`: `Some(damage)` or `None` for
/// a miss.
fn outcome(w: &SimulationWorld, mon: ActorId, events: &[GameEvent]) -> Option<u32> {
    let hits: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            GameEvent::AttackLanded {
                attacker,
                target,
                damage,
                ..
            } if *attacker == w.player_id && *target == mon => Some(Some(*damage)),
            GameEvent::AttackMissed { attacker, target }
                if *attacker == w.player_id && *target == mon =>
            {
                Some(None)
            }
            _ => None,
        })
        .collect();
    assert_eq!(hits.len(), 1, "one attack: {events:?}");
    hits[0]
}

/// The rings the hero puts on before the attack: (kind, spe).
type Rings<'a> = &'a [(K, i8)];

fn ringed(rings: Rings) -> SimulationWorld {
    let mut w = hero();
    for (&(kind, spe), hand) in rings.iter().zip([RingHand::Left, RingHand::Right]) {
        wear_ring(&mut w, kind, spe, hand);
    }
    w
}

/// A bare-handed melee swing at a golem of `ac` with `rings` on, the
/// generator reseeded to `seed` after the rings went on.
fn swing(rings: Rings, ac: i32, seed: u64) -> Option<u32> {
    let mut w = ringed(rings);
    let mon = target(&mut w, ac);
    w.rng = SeedableRng::seed_from_u64(seed);
    let events = w.step_player_action(ActionAst::MeleeAttack(EAST));
    outcome(&w, mon, &events)
}

/// One dagger thrown east at a golem of `ac` with `rings` on, every draw
/// `raw % x`.
fn throw_dagger(rings: Rings, ac: i32, raw: u64) -> Option<u32> {
    let mut w = ringed(rings);
    let mon = target(&mut w, ac);
    let dagger = carry(&mut w, K::DAGGER, 0);
    w.attach_raw(vec![raw; 4096]);
    let item = index(&w, dagger);
    let events = w.step_player_action(ActionAst::Throw {
        item,
        count: None,
        shotlimit: Some(1),
        dir: Some(Direction::East),
    });
    w.attach_raw(Vec::new());
    outcome(&w, mon, &events)
}

/// The lowest target AC that `attack` hits: to-hit `tmp` grows with AC
/// one for one (C `find_mac`), so the threshold moves by exactly the
/// rest of `tmp`.
fn hit_threshold(attack: impl Fn(i32) -> Option<u32>) -> i32 {
    let ac = (-20..=40).find(|&ac| attack(ac).is_some()).unwrap();
    assert!(attack(ac + 5).is_some(), "hits stay hits as AC rises");
    ac
}

#[test]
fn increase_damage_ring_adds_its_charge_to_melee_damage() {
    // C uhitm.c:1450: dmgbonus = u.udaminc, then the Str bonus (0 at St
    // 10) and bare hands' Basic +1 (weapon.c weapon_dam_bonus); a sure
    // hit at AC 30.
    for seed in 0..24 {
        let plain = swing(&[], 30, seed).unwrap();
        assert!((2..=3).contains(&plain), "rnd(2) + 1: {plain}");
        let plus3 = swing(&[(K::RIN_INCREASE_DAMAGE, 3)], 30, seed).unwrap();
        assert_eq!(plus3, plain + 3, "seed {seed}");
        // A negative ring cannot turn a hit into no damage (uhitm.c:1503).
        let minus5 = swing(&[(K::RIN_INCREASE_DAMAGE, -5)], 30, seed).unwrap();
        assert_eq!(minus5, 1, "seed {seed}");
    }
}

#[test]
fn increase_accuracy_ring_adds_its_charge_to_melee_to_hit() {
    // C uhitm.c:376: tmp = 1 + abon() + find_mac(mtmp) + u.uhitinc + ...
    let plain = hit_threshold(|ac| swing(&[], ac, 7));
    let plus3 = hit_threshold(|ac| swing(&[(K::RIN_INCREASE_ACCURACY, 3)], ac, 7));
    let minus2 = hit_threshold(|ac| swing(&[(K::RIN_INCREASE_ACCURACY, -2)], ac, 7));
    assert_eq!((plus3, minus2), (plain - 3, plain + 2));
    // The damage ring leaves to-hit alone.
    let dam = hit_threshold(|ac| swing(&[(K::RIN_INCREASE_DAMAGE, 3)], ac, 7));
    assert_eq!(dam, plain);
}

#[test]
fn thrown_dagger_gets_both_ring_bonuses() {
    // C dothrow.c:2036: tmp = -1 + Luck + find_mac(mon) + u.uhitinc + ...;
    // a thrown (not fired) dagger's hmon takes u.udaminc and the Str
    // bonus (uhitm.c:1450-1468).
    let both: Rings = &[(K::RIN_INCREASE_ACCURACY, 3), (K::RIN_INCREASE_DAMAGE, 4)];
    for raw in [3, 9, 14] {
        let plain = hit_threshold(|ac| throw_dagger(&[], ac, raw));
        let ringed = hit_threshold(|ac| throw_dagger(both, ac, raw));
        assert_eq!(ringed, plain - 3, "raw {raw}");
        let dmg = throw_dagger(&[], 40, raw).unwrap();
        let more = throw_dagger(both, 40, raw).unwrap();
        assert_eq!(more, dmg + 4, "raw {raw}");
    }
}

#[test]
fn tossed_up_dagger_takes_the_damage_ring() {
    // C dothrow.c:1377: `if (dmg > 0) dmg += u.udaminc`, then no less
    // than 0. Every draw is 81 % x: the dagger hits the ceiling and falls
    // for rnd(4) = 2 (throw_tests' throw_up_falls_on_head).
    let toss = |spe: Option<i8>, helmet: bool| {
        let mut w = match spe {
            Some(spe) => ringed(&[(K::RIN_INCREASE_DAMAGE, spe)]),
            None => hero(),
        };
        if helmet {
            let helm = carry(&mut w, K::DWARVISH_IRON_HELM, 0);
            w.setworn(Some(helm), WornMask::W_ARMH);
        }
        let dagger = carry(&mut w, K::DAGGER, 0);
        let hp = w.arena.actors[w.player_id].hp;
        w.attach_raw(vec![81; 4096]);
        let item = index(&w, dagger);
        w.step_player_action(ActionAst::Throw {
            item,
            count: None,
            shotlimit: None,
            dir: Some(Direction::Up),
        });
        w.attach_raw(Vec::new());
        hp - w.arena.actors[w.player_id].hp
    };
    assert_eq!(toss(None, false), 2);
    assert_eq!(toss(Some(3), false), 5);
    // A hard helmet takes it down to 1 first; the ring adds after.
    assert_eq!(toss(Some(3), true), 4);
    assert_eq!(toss(Some(-5), false), 0);
}
