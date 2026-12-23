//! S10, the calls the call tree found on merged M5b cards (`--calls`):
//! `hurtle_step`'s `trapname` and `weight_cap`, `zap_over_floor`'s secret
//! door.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_data::ItemKindId as K;
use nethacked_sim::GameEvent;
use nethacked_types::{DoorState, Tile, TrapType};

use crate::theft_tests::carry;
use walk::{at, room, set_trap, HERO};

fn lines(events: &[GameEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// C dothrow.c:963-964 hurtle_step: `if (ttmp->tseen) You("pass right over
/// %s.", an(trapname(ttmp->ttyp, FALSE)));`: a hidden trap says nothing.
#[test]
fn a_hurtling_hero_passes_right_over_a_trap_she_has_seen() {
    for (seen, said) in [(true, true), (false, false)] {
        let mut w = room();
        w.vision_recalc();
        let c = at(HERO.0 + 1, HERO.1);
        set_trap(&mut w, c, TrapType::Arrow);
        w.level.traps.get_mut(&c).unwrap().tseen = seen;
        let mut events = Vec::new();
        w.hurtle(1, 0, 3, true, &mut events);
        let over = lines(&events)
            .iter()
            .any(|l| l == "You pass right over an arrow trap.");
        assert_eq!(over, said, "{:?}", lines(&events));
    }
}

/// C zap.c:5397-5408 zap_over_floor: a secret door is converted into a
/// regular door (detect.c cvt_sdoor_to_door) and, seen, "Your bolt reveals
/// a secret door."; unseen off the Rogue level nothing is said. The fire then
/// burns the door away (zap.c:5415).
#[test]
fn a_bolt_reveals_a_secret_door() {
    const ZT_FIRE: i32 = 1; // zap.c:46, AD_FIRE - 1: a wand's bolt of fire
    for blind in [false, true] {
        let mut w = room();
        let door = at(HERO.0 + 3, HERO.1);
        w.level.set_tile(
            door,
            Tile::SecretDoor {
                locked: false,
                trapped: false,
            },
        );
        if blind {
            w.hero.afflictions.transient.blinded = 50;
        }
        w.vision_recalc();
        let mut events = Vec::new();
        w.buzz(ZT_FIRE, 6, w.hero_coord(), 1, 0, &mut events);
        let said = lines(&events);
        let seen = said.iter().any(|l| l == "Your bolt reveals a secret door.");
        assert_eq!(seen, !blind, "{said:?}");
        let state = match *w.level.get_tile(door) {
            Tile::Door { state, .. } => Some(state),
            _ => None,
        };
        assert_eq!(state, Some(DoorState::NoDoor));
    }
}

/// C dothrow.c:822-831 hurtle_step: between two rocks on a diagonal,
/// `inv_weight() + weight_cap() > WT_TOOMUCH_DIAGONAL` (600, weight.h) wedges
/// her with all her belongings; a light pack passes.
#[test]
fn a_heavy_pack_wedges_a_hurtling_hero_into_a_crevice() {
    let wedged = "You and all your belongings get forcefully wedged into a crevice.";
    for (suits, stuck) in [(2, true), (0, false)] {
        let mut w = room();
        w.level.set_tile(at(HERO.0 + 1, HERO.1), Tile::Stone);
        w.level.set_tile(at(HERO.0, HERO.1 + 1), Tile::Stone);
        for _ in 0..suits {
            carry(&mut w, K::PLATE_MAIL, false); // 450 each
        }
        w.vision_recalc();
        let mut events = Vec::new();
        w.hurtle(1, 1, 2, true, &mut events);
        let said = lines(&events);
        assert_eq!(said.iter().any(|l| l == wedged), stuck, "{said:?}");
        assert_eq!(w.hero_coord() == at(HERO.0, HERO.1), stuck);
    }
}
