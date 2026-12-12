//! Gate 2 review, the repair `unicorn` (GR2-18 to GR2-23): what is thrown to a
//! unicorn as a gift, what a hero who does not see it is told, and the order
//! of the identify menu.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{props::intrinsic::FROMOUTSIDE, ItemKindId as K, Prop, WornMask};
use nethacked_sim::{ActionAst, Buc, Coord, Direction, SimulationWorld};

#[path = "support/pack_hero.rs"]
mod pack_hero;
use pack_hero::{act, carry_spe, hero, index};

fn carry(w: &mut SimulationWorld, kind: K, buc: Buc) -> ItemId {
    carry_spe(w, kind, buc, 0)
}

/// A neutral hero with a hostile gray unicorn `far` squares east of her.
fn unicorn(far: usize) -> (SimulationWorld, ActorId) {
    let mut w = hero();
    let at = Coord::new_unchecked(10 + far, 5);
    let mon = w.spawn_monster_by_name("gray unicorn", at).unwrap();
    w.arena.actors[mon].is_peaceful = false;
    w.arena.actors[mon].speed = 0;
    (w, mon)
}

fn throw_east(w: &mut SimulationWorld, id: ItemId) -> Vec<String> {
    let throw = ActionAst::Throw {
        item: index(w, id),
        count: None,
        shotlimit: None,
        dir: Some(Direction::East),
    };
    act(w, throw)
}

// ---- GR2-18: only a sling slings ----

// C: obj.h uslinging; dothrow.c thitmonst
#[test]
fn a_gem_thrown_with_stones_in_hand_is_a_gift() {
    for wielded in [None, Some(K::RUBY), Some(K::FLINT), Some(K::ROCK)] {
        let (mut w, mon) = unicorn(1);
        w.level.no_teleport = true;
        let mut gem = carry(&mut w, K::RUBY, Buc::Uncursed);
        if let Some(kind) = wielded {
            let stack = carry(&mut w, kind, Buc::Uncursed);
            w.arena.items[stack].quantity = 3;
            w.setworn(Some(stack), WornMask::W_WEP);
            if kind == K::RUBY {
                gem = stack; // one of the rubies in her hand
            }
        }
        let look = w.oc_descr(K::RUBY).unwrap().to_string();
        let said = throw_east(&mut w, gem);
        let want = [
            format!("The gray unicorn catches the {look} gem."),
            "The gray unicorn gratefully accepts your gift.".into(),
        ];
        assert_eq!(said[..2], want, "{wielded:?}");
        assert_eq!(w.player_luck, 1, "{wielded:?}");
        assert!(w.arena.actors[mon].is_peaceful, "{wielded:?}");
    }
}

// C: read.c seffect_remove_curse, the quiver's gems
#[test]
fn stones_in_hand_do_not_put_the_quivered_ones_in_use() {
    for (wielded, lifted) in [
        (K::RUBY, false),
        (K::FLINT, false),
        (K::ROCK, false),
        (K::SLING, true),
    ] {
        let mut w = hero();
        let in_hand = carry(&mut w, wielded, Buc::Uncursed);
        let quivered = carry(&mut w, K::FLINT, Buc::Cursed);
        w.setworn(Some(in_hand), WornMask::W_WEP);
        w.setworn(Some(quivered), WornMask::W_QUIVER);
        let scroll = carry(&mut w, K::SCR_REMOVE_CURSE, Buc::Uncursed);
        let read = ActionAst::Read(index(&w, scroll));
        act(&mut w, read);
        let uncursed = w.arena.items[quivered].buc == Buc::Uncursed;
        assert_eq!(uncursed, lifted, "{wielded:?}");
    }
}

// ---- GR2-19, GR2-21: sight alone ----

fn blind(w: &mut SimulationWorld) {
    w.hero.afflictions.transient.blinded = 10;
}

/// Blind, she senses every monster that has a mind.
fn blind_telepath(w: &mut SimulationWorld) {
    blind(w);
    w.set_intrinsic(Prop::Telepat, FROMOUTSIDE);
}

// C: steal.c mpickobj, `!canseemon(mtmp)`
#[test]
fn a_gem_taken_out_of_her_sight_is_unknown_again() {
    let known_after = |state: fn(&mut SimulationWorld)| {
        let (mut w, mon) = unicorn(1);
        w.level.no_teleport = true;
        state(&mut w);
        let ruby = carry(&mut w, K::RUBY, Buc::Cursed);
        w.arena.items[ruby].obj.bknown = true;
        throw_east(&mut w, ruby);
        assert_eq!(
            w.arena.items[ruby].location,
            ItemLocation::CarriedBy(mon),
            "the gift is taken"
        );
        let obj = &w.arena.items[ruby].obj;
        (obj.dknown, obj.bknown)
    };
    assert_eq!(known_after(|_| ()), (true, true));
    assert_eq!(known_after(blind), (false, false));
    // telepathy shows her the unicorn, not what it does with the gem
    assert_eq!(known_after(blind_telepath), (false, false));
}

// C: teleport.c tele_restrict, `canseemon(mon)`
#[test]
fn only_who_sees_the_unicorn_sees_it_held() {
    let said = |state: fn(&mut SimulationWorld)| {
        let (mut w, _) = unicorn(1);
        w.level.no_teleport = true;
        state(&mut w);
        w.makeknown(K::RUBY);
        let ruby = carry(&mut w, K::RUBY, Buc::Uncursed);
        throw_east(&mut w, ruby)
    };
    let held = "A mysterious force prevents the gray unicorn from teleporting!";
    assert_eq!(said(|_| ())[2], held);
    let caught = "The gray unicorn catches the ruby.";
    assert_eq!(said(blind_telepath), [caught]);
}
