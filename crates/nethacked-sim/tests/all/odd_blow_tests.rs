//! Blows and throws of what is no weapon (C uhitm.c `hmon_hitmon_misc_obj`),
//! where no trace goes.

use nethacked_arena::{ActorId, CorpseSpecies, ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, WornMask};
use nethacked_sim::progress::A_STR;
use nethacked_sim::{ActionAst, Buc, SimulationWorld};
use nethacked_types::{Coord, Direction};

#[path = "support/aim.rs"]
mod aim;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::y1_form_tests::pack_hero::{act, carry_spe, hero, index};

const EAST: Coord = Coord::new_unchecked(11, 5);

/// She has no bonus of her strength, and `kind` in hand; a `pm` that she
/// cannot miss sleeps east of her.
fn armed(seed: u64, pm: M, kind: K, spe: i8) -> (SimulationWorld, ActorId, ItemId) {
    let mut w = hero();
    w.progress.attr_base[A_STR] = 10;
    let mon = walk::spawn(&mut w, pm, EAST);
    (w.arena.actors[mon].hp, w.arena.actors[mon].max_hp) = (500, 500);
    w.arena.actors[mon].mon.msleeping = true;
    aim::aim_at(&mut w, mon, 60);
    let obj = carry_spe(&mut w, kind, Buc::Uncursed, spe);
    w.setworn(Some(obj), WornMask::W_WEP);
    one_hero::dice(&mut w, seed);
    (w, mon, obj)
}

fn species(w: &mut SimulationWorld, obj: ItemId, pm: M) {
    let of = CorpseSpecies::Vanilla(pm.c_name().to_owned());
    let item = &mut w.arena.items[obj];
    match item.is_corpse() {
        true => item.corpse_species = Some(of),
        false => item.obj.corpsenm = Some(of),
    }
}

fn strike(w: &mut SimulationWorld) -> Vec<String> {
    act(w, ActionAst::MeleeAttack(EAST))
}

fn throw(w: &mut SimulationWorld, obj: ItemId) -> Vec<String> {
    let throw = ActionAst::Throw {
        item: index(w, obj),
        count: None,
        shotlimit: None,
        dir: Some(Direction::East),
    };
    act(w, throw)
}

fn hurt(w: &SimulationWorld, mon: ActorId) -> u32 {
    500 - w.arena.actors[mon].hp
}

fn has(said: &[String], part: &str) -> bool {
    said.iter().any(|l| l.contains(part))
}

/// The least and the most that `kind` hurts a `pm` over 60 blows.
fn range(pm: M, kind: K, spe: i8, buc: Buc) -> (u32, u32) {
    let blow = |seed| {
        let (mut w, mon, obj) = armed(seed, pm, kind, spe);
        w.arena.items[obj].buc = buc;
        strike(&mut w);
        hurt(&w, mon)
    };
    let all: Vec<u32> = (0..60).map(blow).collect();
    (*all.iter().min().unwrap(), *all.iter().max().unwrap())
}

#[test]
fn what_is_no_weapon_hurts_by_its_weight() {
    let plain = |pm, kind| range(pm, kind, 0, Buc::Uncursed);
    assert_eq!(plain(M::OGRE, K::PLATE_MAIL), (1, 5)); // 450 of weight
    assert_eq!(plain(M::OGRE, K::LEASH), (1, 1));
    assert_eq!(plain(M::OGRE, K::SCR_BLANK_PAPER), (0, 0));
    assert_eq!(plain(M::OGRE, K::CARROT), (0, 0));
    assert_eq!(plain(M::OGRE, K::SPE_BLANK_PAPER), (1, 1));
    // rnd(20) of silver, rnd(4) of a blessing
    let (least, most) = plain(M::IMP, K::SHIELD_OF_REFLECTION);
    // the imp is healed by one at once
    assert!(least >= 1 && (15..=20).contains(&most), "{least} {most}");
    assert_eq!(range(M::GNOME_ZOMBIE, K::LEASH, 0, Buc::Blessed), (2, 5));
}

#[test]
fn a_wet_towel_lashes_by_its_wetness_and_dries() {
    let wet = |pm, spe| range(pm, K::TOWEL, spe, Buc::Uncursed);
    assert_eq!(wet(M::OGRE, 0), (1, 1));
    assert_eq!(wet(M::OGRE, 7), (1, 8));
    let (_, golem) = wet(M::IRON_GOLEM, 7);
    assert!((12..=15).contains(&golem), "{golem}");
    let (mut dried, mut out) = (0, 0);
    for seed in 0..20 {
        let (mut w, _, towel) = armed(seed, M::OGRE, K::TOWEL, 7);
        let said = strike(&mut w);
        let dries = said.iter().any(|l| l == "Your wet towel dries.");
        assert_eq!(w.arena.items[towel].enchantment, 7 - i8::from(dries));
        dried += usize::from(dries);
        let (mut w, _, towel) = armed(seed, M::OGRE, K::TOWEL, 1);
        let said = strike(&mut w);
        let dries = said.iter().any(|l| l.ends_with("towel dries out."));
        assert_eq!(w.arena.items[towel].enchantment, 1 - i8::from(dries));
        out += usize::from(dries);
    }
    assert!(dried > 12 && (4..17).contains(&out), "{dried} {out}");
}

#[test]
fn a_mirror_breaks_and_brings_bad_luck() {
    let (mut w, mon, mirror) = armed(1, M::OGRE, K::MIRROR, 0);
    let said = strike(&mut w);
    assert_eq!(said[0], "You break your looking glass.  That's bad luck!");
    assert!(!has(&said, "You hit"), "{said:?}");
    assert_eq!((w.player_luck, hurt(&w, mon)), (-2, 1));
    assert!(!w.arena.items.contains_key(mirror));
}

#[test]
fn a_corpse_strikes_by_its_size_or_turns_to_stone() {
    for (of, dmg) in [(M::NEWT, 1), (M::HUMAN_ZOMBIE, 3), (M::HILL_GIANT, 5)] {
        let (mut w, mon, corpse) = armed(1, M::OGRE, K::CORPSE, 0);
        species(&mut w, corpse, of);
        strike(&mut w);
        assert_eq!(hurt(&w, mon), dmg, "{of:?}");
    }
    let (mut w, mon, corpse) = armed(1, M::OGRE, K::CORPSE, 0);
    species(&mut w, corpse, M::COCKATRICE);
    let said = strike(&mut w);
    assert_eq!(said[0], "You hit the ogre with the cockatrice corpse.");
    assert!(w.arena.actors.get(mon).is_none_or(|m| m.is_dead));
    assert!(w.arena.items.contains_key(corpse), "it is not used up");
    // one that resists is only struck
    let (mut w, mon, corpse) = armed(1, M::XORN, K::CORPSE, 0);
    species(&mut w, corpse, M::COCKATRICE);
    w.arena.items[corpse].obj.dknown = false;
    let said = strike(&mut w);
    assert_eq!(said[0], "You hit the xorn with a cockatrice corpse.");
    assert_eq!(hurt(&w, mon), 1);
}

/// `quan` eggs of `of` in hand; `laid` by her.
fn eggs(pm: M, of: Option<M>, quan: u32, laid: i8) -> (SimulationWorld, ActorId, ItemId) {
    let (mut w, mon, egg) = armed(3, pm, K::EGG, laid);
    if let Some(of) = of {
        species(&mut w, egg, of);
    }
    w.arena.items[egg].quantity = quan;
    w.arena.items[egg].obj.age = w.scheduler.turn as i64;
    (w, mon, egg)
}

#[test]
fn eggs_break_on_what_they_strike() {
    let (mut w, mon, egg) = eggs(M::OGRE, Some(M::CROCODILE), 3, 1);
    let said = strike(&mut w);
    assert_eq!(said[..2], ["You hit the ogre with some eggs.", "Splat!"]);
    assert_eq!((w.player_luck, hurt(&w, mon)), (-3, 1));
    assert!(!w.arena.items.contains_key(egg));

    let (mut w, _, egg) = eggs(M::OGRE, Some(M::CROCODILE), 9, 1);
    w.arena.items[egg].obj.known = true;
    assert_eq!(
        strike(&mut w)[0],
        "You hit the ogre with the crocodile eggs."
    );
    assert_eq!(w.player_luck, -5);

    let (mut w, mon, egg) = eggs(M::OGRE, None, 1, 0);
    assert_eq!(strike(&mut w)[0], "You hit the ogre with an egg.");
    assert_eq!((w.player_luck, hurt(&w, mon)), (0, 1));
    assert!(!w.arena.items.contains_key(egg));
}

#[test]
fn a_cockatrices_egg_petrifies_and_a_pyrolisks_explodes() {
    let (mut w, mon, egg) = eggs(M::OGRE, Some(M::COCKATRICE), 1, 0);
    let said = strike(&mut w);
    assert_eq!(said[0], "Splat!  You hit the ogre with a petrifying egg!");
    assert!(w.arena.actors.get(mon).is_none_or(|m| m.is_dead));
    assert!(!w.arena.items.contains_key(egg));

    let (mut w, mon, egg) = eggs(M::OGRE, Some(M::PYROLISK), 2, 0);
    let you = w.player_id;
    (w.arena.actors[you].hp, w.arena.actors[you].max_hp) = (200, 200);
    let said = strike(&mut w);
    assert_eq!(said[0], "You hit the ogre with some eggs.");
    assert!(!has(&said, "Splat!") && hurt(&w, mon) >= 3, "{said:?}");
    assert!(w.arena.actors[you].hp < 200, "the blast is about her too");
    assert!(!w.arena.items.contains_key(egg));
}

#[test]
fn an_egg_that_touches_a_cockatrice_is_a_rock() {
    let (mut w, _, egg) = eggs(M::COCKATRICE, Some(M::CROCODILE), 2, 0);
    let said = strike(&mut w);
    assert_eq!(said[1], "The eggs aren't alive any more...");
    let rock = &w.arena.items[egg];
    assert_eq!(w.otyp(egg), Some(K::ROCK));
    assert_eq!(
        (rock.quantity, rock.weight, rock.obj.dknown),
        (2, 20, false)
    );
    assert_eq!(rock.location, ItemLocation::CarriedBy(w.player_id));

    // a stale one is only broken
    let (mut w, _, egg) = eggs(M::COCKATRICE, None, 1, 0);
    w.arena.items[egg].obj.age -= 401;
    assert_eq!(strike(&mut w)[1], "Splat!");
    assert!(!w.arena.items.contains_key(egg));
}

// C: dothrow.c thitmonst: "hmon used it up"
#[test]
fn a_thrown_egg_is_used_up_or_lies_as_a_rock_where_it_struck() {
    let hit = |pm: M, of: Option<M>| {
        (0..40)
            .find_map(|seed| {
                let (mut w, mon, egg) = eggs(pm, of, 1, 0);
                w.setworn(None, WornMask::W_WEP);
                one_hero::dice(&mut w, seed);
                let said = throw(&mut w, egg);
                has(&said, "You hit the").then_some((w, mon, egg, said))
            })
            .expect("one throw of 40")
    };
    let (w, _, egg, said) = hit(M::OGRE, None);
    assert_eq!(said[..2], ["You hit the ogre with an egg.", "Splat!"]);
    assert!(!w.arena.items.contains_key(egg));

    let (w, mon, egg, _) = hit(M::OGRE, Some(M::COCKATRICE));
    assert!(w.arena.actors.get(mon).is_none_or(|m| m.is_dead));
    assert!(!w.arena.items.contains_key(egg));

    let (w, _, egg, said) = hit(M::COCKATRICE, None);
    assert_eq!(said[1], "The egg isn't alive any more...");
    let rock = &w.arena.items[egg];
    assert_eq!(w.otyp(egg), Some(K::ROCK));
    assert_eq!(rock.location, ItemLocation::Floor(EAST));
}

#[test]
fn garlic_frightens_the_undead() {
    for (pm, flees) in [(M::GNOME_ZOMBIE, true), (M::OGRE, false)] {
        let (mut w, mon, clove) = armed(1, pm, K::CLOVE_OF_GARLIC, 0);
        strike(&mut w);
        let flight = w.arena.actors[mon].is_fleeing;
        assert_eq!((flight, hurt(&w, mon)), (flees, 1), "{pm:?}");
        assert!(w.arena.items.contains_key(clove));
    }
}

#[test]
fn an_iron_ball_and_its_chain_strike_by_their_dice() {
    let blow = |seed| {
        let (mut w, mon, ball) = armed(seed, M::OGRE, K::HEAVY_IRON_BALL, 0);
        w.setworn(None, WornMask::W_WEP);
        throw(&mut w, ball);
        hurt(&w, mon)
    };
    let most = (0..60).map(blow).max().unwrap();
    assert!((21..=25).contains(&most), "{most}");
    let (least, most) = range(M::OGRE, K::IRON_CHAIN, 0, Buc::Uncursed);
    assert!(least >= 1 && most <= 5, "{least} {most}");
}

// C: uhitm.c hmon_hitmon_do_hit: shade_aware
#[test]
fn a_shade_feels_no_plate_mail_but_silver() {
    assert_eq!(range(M::SHADE, K::PLATE_MAIL, 0, Buc::Uncursed), (0, 0));
    let (least, most) = range(M::SHADE, K::SHIELD_OF_REFLECTION, 0, Buc::Uncursed);
    assert!(least >= 2 && most > 12, "{least} {most}");
}
