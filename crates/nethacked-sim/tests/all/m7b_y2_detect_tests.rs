//! Card Y2 of M7b: what magic detection sees, keeps on the map and asks
//! (GR30-15 to GR30-17), where no trace goes.

use nethacked_core::Reply;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::question::{MagicAsk, PendingQuestion};
use nethacked_sim::{ActionAst, Buc};
use nethacked_types::{Tile, TrapType};

#[path = "support/asked.rs"]
mod asked;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::m7b_y2_blows_tests::zap_east;
use crate::y1_form_tests::pack_hero::{act, carry_spe, hero, index};
use asked::{answer, clock};
use walk::{at, give, set_trap, spawn};

// C: detect.c object_detect: the loop over fmon ends at the first gold
#[test]
fn blessed_detection_sees_no_pack_beyond_the_first_gold() {
    let mut w = hero();
    let mons = [at(11, 5), at(12, 5)].map(|c| spawn(&mut w, M::DWARF, c));
    let rich = w.fmon()[0]; // the newest
    let poor = mons.into_iter().find(|m| *m != rich).unwrap();
    give(&mut w, rich, K::GOLD_PIECE);
    let seen = give(&mut w, rich, K::WAN_SLEEP);
    let unseen = give(&mut w, poor, K::WAN_DIGGING);
    for id in [seen, unseen] {
        w.arena.items[id].obj.dknown = false;
    }
    let potion = carry_spe(&mut w, K::POT_OBJECT_DETECTION, Buc::Blessed, 0);
    let item = index(&w, potion);
    act(&mut w, ActionAst::Quaff(Some(item)));
    assert!(w.arena.items[seen].obj.dknown);
    assert!(!w.arena.items[unseen].obj.dknown);
}

// C: detect.c findone: magic_map_background, blind or not
#[test]
fn a_blind_hero_has_what_she_finds_on_her_map() {
    let mut w = hero();
    let secret = Tile::SecretDoor {
        locked: false,
        trapped: false,
    };
    w.level.set_tile(at(13, 5), secret);
    w.level.set_tile(at(13, 6), Tile::SecretCorr);
    w.hero.afflictions.transient.blinded = 100;
    let said = zap_east(&mut w, K::WAN_SECRET_DOOR_DETECTION);
    assert!(said.iter().any(|l| l.contains("secret door")), "{said:?}");
    let on_map = |c| w.remembered_glyph(c).map(|(ch, _)| ch);
    assert_eq!(
        (on_map(at(13, 5)), on_map(at(13, 6))),
        (Some('+'), Some('#'))
    );
}

// C: read.c doread: trycall after detect.c trap_detect's look about the map
#[test]
fn the_scroll_is_named_after_the_look_at_the_traps() {
    let mut w = hero();
    let far = at(30, 5);
    w.level.set_tile(far, Tile::Room);
    set_trap(&mut w, far, TrapType::Pit);
    w.hero.afflictions.transient.confused = 50;
    let scroll = carry_spe(&mut w, K::SCR_GOLD_DETECTION, Buc::Uncursed, 0);
    let (item, before) = (index(&w, scroll), clock(&w));
    act(&mut w, ActionAst::Read(item));
    let browses = matches!(&w.pending, Some(PendingQuestion::Magic(q))
        if matches!(q.ask, MagicAsk::Browse { .. }));
    assert!(browses, "she looks about the map");
    answer(&mut w, Reply::Quit);
    assert!(matches!(w.pending, Some(PendingQuestion::Call(_))));
    assert_eq!(clock(&w), before, "the command is not over");
    answer(&mut w, Reply::Text("traps".into()));
    assert!(w.pending.is_none());
    assert_eq!(w.oc_uname(K::SCR_GOLD_DETECTION), Some("traps"));
    assert_eq!(clock(&w).0, before.0 + 1);
}
