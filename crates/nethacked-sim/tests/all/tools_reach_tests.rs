//! M7c T2: what the traces `t2-*` do not play: a special object thrown at the quest leader, and
//! `f` with a pole-weapon or a whip in her hands.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/pack_hero.rs"]
mod pack_hero;

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_sim::{ActionAst, Buc, Coord, Direction, SimulationWorld};
use nethacked_types::Locale;
use pack_hero::{act, carry_spe, hero, index};

/// Her leader, peaceful, `far` squares east of her.
fn leader(far: usize) -> (SimulationWorld, ActorId) {
    let mut w = hero();
    let norn = w.spawn_monster_by_name("Norn", Coord::new_unchecked(10 + far, 5));
    let norn = norn.unwrap();
    let m = &mut w.arena.actors[norn];
    (m.is_peaceful, m.speed) = (true, 0);
    m.mon.m_id = 77;
    w.quest_state.leader_m_id = 77;
    (w, norn)
}

fn throws(w: &mut SimulationWorld, kind: K) -> (ItemId, Vec<String>) {
    let item = carry_spe(w, kind, Buc::Uncursed, 0);
    let throw = ActionAst::Throw {
        item: index(w, item),
        count: None,
        shotlimit: None,
        dir: Some(Direction::East),
    };
    (item, act(w, throw))
}

fn carried(w: &SimulationWorld, by: ActorId, item: ItemId) -> bool {
    w.arena.items_carried_by(by).contains(&item)
}

// C: dothrow.c thitmonst, quest.c finish_quest
#[test]
fn the_leader_names_what_she_throws_him_and_gives_it_back() {
    let bell = [
        "The Norn catches the silver bell.",
        "\"Ah, I see you've found the Bell of Opening.\"",
        "The Norn hands the Bell of Opening back to you.",
    ];
    let fake = [
        "The Norn catches the Amulet of Yendor.",
        "\"Sorry to say, this is a mere imitation of the true Amulet of Yendor.\"",
        "The Norn tosses the cheap plastic imitation of the Amulet of Yendor back to you.",
    ];
    for (kind, far, want) in [
        (K::BELL_OF_OPENING, 1, bell),
        (K::FAKE_AMULET_OF_YENDOR, 2, fake),
    ] {
        let (mut w, _) = leader(far);
        let (item, said) = throws(&mut w, kind);
        assert_eq!(said, want);
        assert!(carried(&w, w.player_id, item));
        assert!(!w.quest_state.qcompleted && !w.quest_state.got_thanks);
    }
}

// C: quest.c finish_quest
#[test]
fn the_quest_artifact_thrown_at_the_leader_ends_the_quest() {
    let (mut w, _) = leader(1);
    w.quest_state.artifact_location = nethacked_core::ArtifactLocation::CarriedByHero;
    let (item, said) = throws(&mut w, K::ART_ORB_OF_FATE);
    assert!(w.quest_state.qcompleted && w.quest_state.got_thanks);
    assert!(carried(&w, w.player_id, item) && w.arena.items[item].obj.known);
    let last = said.last().unwrap();
    assert_eq!(last, "The Norn hands the Orb of Fate back to you.");
}

// C: dothrow.c thitmonst
#[test]
fn the_leader_keeps_what_the_invocation_used_up_and_all_when_angry() {
    let (mut w, norn) = leader(1);
    w.plight.uevent.invoked = true;
    w.set_locale(Locale::Uk);
    let (bell, said) = throws(&mut w, K::BELL_OF_OPENING);
    assert!(carried(&w, norn, bell));
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(said[2].contains("Odin"), "{said:?}");
    let (mut w, norn) = leader(1);
    w.arena.actors[norn].is_peaceful = false;
    let (bell, said) = throws(&mut w, K::BELL_OF_OPENING);
    assert!(carried(&w, norn, bell));
    assert_eq!(said[0], "The Norn catches the silver bell.");
}

// C: dothrow.c dofire
#[test]
fn f_applies_the_polearm_or_the_whip_in_her_hands() {
    for kind in [K::HALBERD, K::BULLWHIP] {
        let mut w = hero();
        let item = carry_spe(&mut w, kind, Buc::Uncursed, 0);
        w.setworn(Some(item), WornMask::W_WEP);
        assert_eq!(w.fire_applies(), Some(item));
        w.spawn_monster_by_name("newt", Coord::new_unchecked(12, 5));
        let said = act(&mut w, ActionAst::Fire(Direction::None));
        // the polearm hits the one it reaches, the whip asks where
        let strikes = said.iter().any(|l| l.contains("the newt"));
        assert_eq!(strikes, kind == K::HALBERD, "{said:?}");
        assert_eq!(w.pending_question().is_some(), kind == K::BULLWHIP);
        w.pending = None;
        // a readied missile is thrown first
        let dagger = carry_spe(&mut w, K::DAGGER, Buc::Uncursed, 0);
        w.setworn(Some(dagger), WornMask::W_QUIVER);
        assert_eq!(w.fire_applies(), None);
    }
}
