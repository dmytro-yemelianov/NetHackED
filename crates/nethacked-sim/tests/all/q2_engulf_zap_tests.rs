//! Q2: the zap of a hero inside an engulfer (C zap.c `weffects` with
//! `u.uswallow`, `bhitm`, `release_hold`, `dobuzz`; dig.c `zap_dig`).

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/stacks.rs"]
mod stacks;

use nethacked_arena::ActorId;
use nethacked_data::ItemKindId as K;
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Coord, Direction, Locale};
use stacks::{act, carry, hero, index};

/// The hero inside a hostile `name` of 500 hit points that does not move,
/// and a giant ant east of them both, which the zap must not reach.
fn inside(name: &str) -> (SimulationWorld, ActorId, ActorId) {
    let mut w = hero();
    let here = w.hero_coord();
    let east = |n| Coord::new_unchecked(here.x + n, here.y);
    let mon = w.spawn_monster_by_name(name, east(2)).unwrap();
    let ant = w.spawn_monster_by_name("giant ant", east(1)).unwrap();
    for id in [mon, ant] {
        let a = &mut w.arena.actors[id];
        (a.hp, a.max_hp, a.speed, a.movement, a.is_peaceful) = (500, 500, 0, 0, false);
    }
    w.arena.actors[mon].coord = here; // C gulpmu puts it on her square
    (w.plight.ustuck, w.plight.uswallow, w.plight.uswldtim) = (Some(mon), true, 20);
    (w, mon, ant)
}

/// The hero zaps a new wand of `kind`, of four charges, to the east.
fn zap(w: &mut SimulationWorld, kind: K) -> Vec<String> {
    let wand = carry(w, kind, 1);
    w.arena.items[wand].enchantment = 4;
    let (item_index, expected_item) = (index(w, wand) as u32, Some(wand));
    let (dir, energy) = (Direction::East, 6);
    act(
        w,
        ActionAst::ZapSelectedWand {
            item_index,
            expected_item,
            dir,
            energy,
        },
    )
}

// C: dig.c zap_dig (dig.c:1568-1582)
#[test]
fn digging_pierces_the_purple_worm_and_lets_the_hero_out() {
    let (mut w, worm, ant) = inside("purple worm");
    let said = zap(&mut w, K::WAN_DIGGING);
    assert!(
        said.contains(&"You pierce the purple worm's stomach wall!".to_string()),
        "{said:?}"
    );
    assert_eq!(w.arena.actors[worm].hp, 1, "almost dead");
    assert!(!w.plight.uswallow && w.plight.ustuck.is_none(), "{said:?}");
    assert_eq!(w.arena.actors[ant].hp, 500, "the zap stayed inside");
    assert!(
        w.oc_name_known(K::WAN_DIGGING),
        "weffects discloses zap_dig"
    );
}

// C: dig.c zap_dig
#[test]
fn the_ukrainian_hero_pierces_the_wall_too() {
    let (mut w, _, _) = inside("purple worm");
    w.locale = Locale::Uk;
    let said = zap(&mut w, K::WAN_DIGGING);
    assert!(
        said.iter()
            .any(|l| l.starts_with("Ви пробиваєте стінку — шлунок (")),
        "{said:?}"
    );
}

// C: zap.c bhitm (zap.c:202: u.uswallow is a sure hit)
#[test]
fn striking_from_inside_hits_the_engulfer() {
    let (mut w, worm, ant) = inside("purple worm");
    let said = zap(&mut w, K::WAN_STRIKING);
    assert!(
        said.iter()
            .any(|l| l.starts_with("The wand hits the purple worm")),
        "{said:?}"
    );
    let hp = w.arena.actors[worm].hp;
    assert!((476..=498).contains(&hp), "d(2,12): {hp}");
    assert_eq!(w.arena.actors[ant].hp, 500);
    assert!(w.plight.uswallow);
}

// C: zap.c dobuzz (zap.c:4802-4818)
#[test]
fn a_bolt_of_fire_rips_into_the_engulfer() {
    let (mut w, worm, ant) = inside("purple worm");
    let said = zap(&mut w, K::WAN_FIRE);
    assert!(
        said.iter()
            .any(|l| l.starts_with("The bolt of fire rips into the purple worm")),
        "{said:?}"
    );
    assert!(w.arena.actors[worm].hp < 500);
    assert_eq!(w.arena.actors[ant].hp, 500);
}

// C: zap.c bhitm, release_hold (zap.c:387-391, 583-591)
#[test]
fn opening_makes_the_purple_worm_open_its_mouth() {
    let (mut w, _, _) = inside("purple worm");
    let said = zap(&mut w, K::WAN_OPENING);
    assert!(
        said.contains(&"The purple worm opens its mouth!".to_string()),
        "{said:?}"
    );
    assert!(!w.plight.uswallow, "{said:?}");
}

// C: zap.c bhitm (zap.c:218-231)
#[test]
fn slow_monster_disrupts_a_fog_cloud() {
    let (mut w, _, _) = inside("fog cloud");
    let said = zap(&mut w, K::WAN_SLOW_MONSTER);
    let i = said.iter().position(|l| l == "You disrupt the fog cloud!");
    assert!(
        i.is_some_and(|i| said[i + 1] == "A huge hole opens up..."),
        "{said:?}"
    );
    assert!(!w.plight.uswallow);
}
