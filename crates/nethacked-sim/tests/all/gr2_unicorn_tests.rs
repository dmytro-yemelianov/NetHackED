//! Gate 2 review, the repair `unicorn` (GR2-18 to GR2-23): what is thrown to a
//! unicorn as a gift, what a hero who does not see it is told, and the order
//! of the identify menu.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{props::intrinsic::FROMOUTSIDE, ItemKindId as K, Prop, WornMask};
use nethacked_sim::{ActionAst, Buc, Coord, Direction, InvRow, InvView, SimulationWorld, Tile};
use nethacked_types::{ItemClass, Locale};

#[path = "support/pack_hero.rs"]
mod pack_hero;
use pack_hero::{act, carry_spe, hero, index};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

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

// ---- GR2-20: a monster she cannot spot is "it" ----

// C: do_name.c x_monnam, do_it
#[test]
fn an_unseen_unicorn_is_it() {
    let said = |state: fn(&mut SimulationWorld), locale| {
        let (mut w, _) = unicorn(2);
        w.level.no_teleport = true;
        w.set_locale(locale);
        state(&mut w);
        w.makeknown(K::RUBY);
        let ruby = carry(&mut w, K::RUBY, Buc::Uncursed);
        throw_east(&mut w, ruby)
    };
    let caught = "It catches the ruby.";
    assert_eq!(said(blind, Locale::En), [caught]);
    // she sees no farther than the next square in the dark
    let dark = |w: &mut SimulationWorld| (w.level.is_dark, w.level.lit) = (true, None);
    let thanks = "It gratefully accepts your gift.";
    assert_eq!(said(dark, Locale::En), [caught, thanks]);
    let named = "The gray unicorn catches the ruby.";
    assert_eq!(said(blind_telepath, Locale::En), [named]);
    assert!(said(blind, Locale::Uk)[0].starts_with("Щось ловить: "));
}

// C: dothrow.c tmiss, zap.c hit and miss
#[test]
fn a_missile_tells_no_name_in_the_dark() {
    // rnd(20) of the to-hit roll: 1 hits, 20 misses
    let cases = [
        (1, false, "The dagger hits the gray unicorn"),
        (1, true, "The dagger hits it"),
        (20, false, "The dagger misses the gray unicorn"),
        (20, true, "The dagger misses"),
    ];
    for (roll, dark, want) in cases {
        let (mut w, mon) = unicorn(2);
        w.level.is_dark = dark;
        w.arena.actors[mon].hp = 200;
        let dagger = carry(&mut w, K::DAGGER, Buc::Uncursed);
        w.attach_raw(vec![roll - 1]);
        let said = throw_east(&mut w, dagger);
        // C exclam: "." or "!" by the damage
        let told = |l: &String| l.trim_end_matches(['.', '!']) == want;
        assert!(said.iter().any(told), "{want} {said:?}");
    }
}

// C: zap.c bhit, `!Blind && canspotmon(mtmp)`
#[test]
fn a_rock_skips_over_an_eel_she_does_not_see() {
    for dark in [false, true] {
        let mut w = hero();
        for x in [11, 12] {
            let at = Coord::new_unchecked(x, 5);
            w.level.set_tile(at, Tile::Pool { frozen: false });
        }
        let at = Coord::new_unchecked(12, 5);
        let eel = w.spawn_monster_by_name("giant eel", at).unwrap();
        w.arena.actors[eel].coord = at; // no one is spawned in water
        w.arena.actors[eel].speed = 0;
        w.level.is_dark = dark;
        let rock = carry(&mut w, K::ROCK, Buc::Uncursed);
        // skiprange's rnd(2) and rnd(3), and rn2(3): it may skip
        w.attach_raw(vec![0, 2, 0]);
        let said = throw_east(&mut w, rock);
        assert_eq!(said[0], "The rock skips.", "{said:?}");
        let over = said.iter().find(|l| l.contains(" passes over "));
        let want = "The rock passes over the giant eel.".to_string();
        assert_eq!(over, (!dark).then_some(&want), "{said:?}");
    }
}

// ---- GR2-22: telepathy is judged before the unicorn leaves ----

/// What she is told when the unicorn next to her goes to `to`, out of her
/// sight, and she wears a helm of `helm`.
fn leaves_to(helm: K, to: (usize, usize)) -> Vec<String> {
    let (mut w, mon) = unicorn(1);
    for (x, y) in (1..79).flat_map(|x| (0..21).map(move |y| (x, y))) {
        let room = (8..=12).contains(&x) && (3..=7).contains(&y);
        let tile = if room || (x, y) == to {
            Tile::Room
        } else {
            Tile::Stone
        };
        w.level.set_tile(Coord::new_unchecked(x, y), tile);
    }
    let helm = carry(&mut w, helm, Buc::Uncursed);
    w.setworn(Some(helm), WornMask::W_ARMH);
    let ruby = carry(&mut w, K::RUBY, Buc::Uncursed);
    // the gift of a gem she knows nothing about draws nothing; then rnd(79)
    // and rn2(21) of rloc
    w.attach_raw(vec![to.0 as u64 - 1, to.1 as u64]);
    let said = throw_east(&mut w, ruby);
    let at = Coord::new_unchecked(to.0, to.1);
    assert_eq!(w.arena.actors[mon].coord, at);
    said[2..].to_vec()
}

// C: teleport.c rloc_to_core
#[test]
fn a_telepath_is_not_told_what_she_senses_to_vanish() {
    let gone = "The gray unicorn vanishes!";
    assert_eq!(leaves_to(K::HELMET, (40, 15)), [gone]);
    // the helm senses it at 1 square, not at 31
    assert!(leaves_to(K::HELM_OF_TELEPATHY, (40, 15)).is_empty());
    // and behind stone, within 8 squares, it does
    let back = "The gray unicorn vanishes and reappears close by.";
    assert_eq!(leaves_to(K::HELM_OF_TELEPATHY, (15, 5)), [back]);
}

// ---- GR2-23: the identify menu goes by invletter_value ----

// C: invent.c invletter_value, sortloot_cmp
#[test]
fn the_overflow_letter_is_last_in_the_identify_menu() {
    let mut w = hero();
    w.makeknown(K::SCR_IDENTIFY);
    for (kind, letter) in [
        (K::RIN_HUNGER, '#'),
        (K::RIN_ADORNMENT, 'B'),
        (K::RIN_STEALTH, '#'),
        (K::RIN_WARNING, 'a'),
        (K::WAN_SLEEP, 'A'),
    ] {
        let id = carry(&mut w, kind, Buc::Uncursed);
        w.arena.items[id].obj.invlet = letter;
    }
    let scroll = carry(&mut w, K::SCR_IDENTIFY, Buc::Cursed);
    w.arena.items[scroll].obj.invlet = 'z';
    // with letters the pack goes by them
    let item = w.invent().iter().position(|id| *id == scroll).unwrap();
    act(&mut w, ActionAst::Read(item));
    let rows = w.pending_question().unwrap().rows;
    let letters: String = rows.iter().map(|r| r.letter).collect();
    assert_eq!(letters, "aB##A");
    // the order of `i`, two '#' as they lie in the pack
    let InvView::Menu(listed) = w.display_pickinv(None, None) else {
        panic!("no menu");
    };
    let listed = listed.iter().filter_map(|row| match row {
        InvRow::Item { id, .. } => *id,
        InvRow::Heading(_) => None,
    });
    let asked: Vec<_> = rows.iter().map(|r| r.item).collect();
    assert_eq!(asked, listed.collect::<Vec<_>>());
    assert_eq!(w.arena.items[asked[0]].class, ItemClass::Ring);
}
