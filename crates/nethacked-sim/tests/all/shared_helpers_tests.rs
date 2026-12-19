//! M5b H0: the helpers the monsters' attacks share, against C (mhitu.c
//! `hitmsg`, `mswings_verb`, `u_slip_free`, `magic_negation`, `mdamageu`;
//! uhitm.c `mhitm_mgc_atk_negated`; mhitm.c `slept_monst`, `xdrainenergym`;
//! mondata.c `monstseesu`, `monstunseesu`, monst.h `monstunseesu_prop`).
//! Each call runs on a tape of C's draws, so a draw C does not make fails.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/pack_hero.rs"]
mod pack_hero;

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::SwingVerb;
use nethacked_sim::monmove::lined::M_SEEN_FIRE;
use nethacked_sim::oracle::Draw;
use nethacked_sim::{Buc, Coord, GameEvent, SimulationWorld, Tile};
use nethacked_types::{Attack, AttackType as At, DamageType as Ad};
use pack_hero::{hero, lines};

/// The draws C makes in the call, in its order: function, arguments, result.
fn tape(w: &mut SimulationWorld, draws: Draws) {
    let draw = |(func, args, result): &(&str, &[i64], i64)| Draw {
        func: (*func).into(),
        args: args.to_vec(),
        result: *result,
        site: String::new(),
    };
    w.attach_tape(draws.iter().map(draw).collect());
}

/// The lines of `f`, which makes exactly the draws `draws`.
fn on_tape(
    w: &mut SimulationWorld,
    draws: Draws,
    f: impl FnOnce(&mut SimulationWorld, &mut Vec<GameEvent>),
) -> Vec<String> {
    tape(w, draws);
    let mut events = Vec::new();
    f(w, &mut events);
    assert_eq!(w.tape_left(), 0, "C makes more draws");
    lines(&events)
}

/// A hostile monster on `x`, 5, in sight of the hero on (10, 5).
fn monster(w: &mut SimulationWorld, name: &str, x: usize) -> ActorId {
    let at = Coord::new_unchecked(x, 5);
    let mon = w.spawn_monster_by_name(name, at).expect(name);
    for id in w.minvent(mon) {
        w.arena.destroy_item(id);
    }
    let m_id = 100 + w.arena.actors.len() as u32; // a staged monster has no number of C's
    let m = &mut w.arena.actors[mon];
    assert_eq!(m.coord, at, "{name} stands where the test wants it");
    (m.is_peaceful, m.is_tame, m.mon.msleeping) = (false, false, false);
    m.mon.m_id = m_id;
    w.vision_recalc();
    mon
}

/// The hero puts on a new `kind` in the slot `mask`.
fn wear(w: &mut SimulationWorld, kind: K, buc: Buc, mask: WornMask) -> ItemId {
    let id = pack_hero::carry_spe(w, kind, buc, 0);
    w.setworn(Some(id), mask);
    id
}

type Draws<'a> = &'a [(&'a str, &'a [i64], i64)];

/// `mswings_verb` of a new `kind`, which makes exactly the draws `draws`.
fn verb(w: &mut SimulationWorld, kind: K, spe: i8, bash: bool, draws: Draws) -> SwingVerb {
    let id = pack_hero::new_object(w, kind, ItemLocation::Limbo, Buc::Uncursed, spe);
    tape(w, draws);
    let v = w.mswings_verb(id, bash);
    assert_eq!(w.tape_left(), 0, "{kind:?}");
    v
}

fn attack(at: At, ad: Ad) -> Attack {
    Attack { at, ad, n: 1, d: 6 }
}

#[test]
fn hitmsg_names_the_attack_as_c() {
    let mut w = hero();
    let jackal = monster(&mut w, "jackal", 11);
    let cases = [
        (At::Bite, "The jackal bites!"),
        (At::Kick, "The jackal kicks!"),
        (At::Sting, "The jackal stings!"),
        (At::Butt, "The jackal butts!"),
        (At::Touch, "The jackal touches you!"),
        (At::Tentacle, "The jackal's tentacles suck your brain!"),
        (At::Explode, "The jackal explodes!"),
        (At::Boom, "The jackal explodes!"),
        (At::Claw, "The jackal hits!"),
        (At::Weapon, "The jackal hits!"),
    ];
    for (at, line) in cases {
        let said = on_tape(&mut w, &[], |w, ev| {
            w.hitmsg(jackal, &attack(at, Ad::Phys), Some(0), ev)
        });
        assert_eq!(said, [line], "{at:?}");
    }
}

/// The lines of `mon`'s hit with `mattk` from its attack `slot`.
fn hit(w: &mut SimulationWorld, mon: ActorId, mattk: Attack, slot: Option<usize>) -> Vec<String> {
    on_tape(w, &[], |w, ev| w.hitmsg(mon, &mattk, slot, ev))
}

#[test]
fn hitmsg_says_again_for_the_next_slot_of_the_same_kind() {
    let mut w = hero();
    let jackal = monster(&mut w, "jackal", 11);
    let other = monster(&mut w, "jackal", 9);
    let (bite, claw) = (attack(At::Bite, Ad::Phys), attack(At::Claw, Ad::Phys));
    assert_eq!(hit(&mut w, jackal, bite, Some(0)), ["The jackal bites!"]);
    assert_eq!(
        hit(&mut w, jackal, bite, Some(1)),
        ["The jackal bites again!"]
    );
    assert_eq!(
        hit(&mut w, jackal, bite, Some(2)),
        ["The jackal bites again!"]
    );
    // its first attack once more (its next move): not the slot after the last
    assert_eq!(hit(&mut w, jackal, bite, Some(0)), ["The jackal bites!"]);
    // another kind of attack in the next slot, then a bite after it
    assert_eq!(hit(&mut w, jackal, claw, Some(1)), ["The jackal hits!"]);
    assert_eq!(hit(&mut w, jackal, bite, Some(2)), ["The jackal bites!"]);
    // another monster's next slot
    assert_eq!(hit(&mut w, other, bite, Some(3)), ["The jackal bites!"]);
    // an attack getmattk copied into its buffer is no slot: the next is not "again"
    assert_eq!(hit(&mut w, other, bite, None), ["The jackal bites!"]);
    assert_eq!(hit(&mut w, other, bite, Some(4)), ["The jackal bites!"]);
}

#[test]
fn a_monster_avoids_harm_aloud_only_in_a_fight_the_hero_sees() {
    let mut w = hero();
    let jackal = monster(&mut w, "jackal", 11);
    let newt = monster(&mut w, "newt", 9);
    let at = ItemLocation::CarriedBy(newt);
    let cloak = pack_hero::new_object(&mut w, K::CLOAK_OF_PROTECTION, at, Buc::Uncursed, 0);
    w.arena.items[cloak].obj.owornmask = WornMask::W_ARMC.bits();
    w.arena.actors[newt].mon.misc_worn_check |= WornMask::W_ARMC.bits();
    assert_eq!(w.magic_negation(newt), 3);
    let negated = |w: &mut SimulationWorld| {
        let mut n = false;
        let said = on_tape(w, &[("rn2", &[10], 0)], |w, ev| {
            n = w.mhitm_mgc_atk_negated(jackal, newt, true, ev);
        });
        (n, said)
    };
    // gv.vis is mattackm's (H2): false until a monster fight sets it
    assert_eq!(negated(&mut w), (true, vec![]));
    w.attack.vis = true;
    let line = "The newt avoids harm.".to_string();
    assert_eq!(negated(&mut w), (true, vec![line]));
    w.hero.afflictions.transient.blinded = 100;
    w.vision_recalc();
    assert_eq!(negated(&mut w), (true, vec![]), "she cannot see the newt");
}

#[test]
fn magic_cancellation_three_stops_nine_in_ten() {
    // C: negated = !(rn2(10) >= 3 * armpro), so MC3 fails only on a 9
    let mut w = hero();
    let jackal = monster(&mut w, "jackal", 11);
    let pid = w.player_id;
    let mut negated = Vec::new();
    for roll in 0..10 {
        let said = on_tape(&mut w, &[("rn2", &[10], roll)], |w, ev| {
            assert!(!w.mhitm_mgc_atk_negated(jackal, pid, true, ev), "MC0");
        });
        assert!(said.is_empty());
    }
    wear(
        &mut w,
        K::CLOAK_OF_PROTECTION,
        Buc::Uncursed,
        WornMask::W_ARMC,
    );
    assert_eq!(w.magic_negation(pid), 3);
    for roll in 0..10 {
        let said = on_tape(&mut w, &[("rn2", &[10], roll)], |w, ev| {
            negated.push(w.mhitm_mgc_atk_negated(jackal, pid, true, ev));
        });
        let thwarted = *negated.last().unwrap();
        assert_eq!(said.len(), usize::from(thwarted), "{said:?}");
        assert!(said.iter().all(|l| l == "You avoid harm."));
        let quiet = on_tape(&mut w, &[("rn2", &[10], roll)], |w, ev| {
            assert_eq!(w.mhitm_mgc_atk_negated(jackal, pid, false, ev), thwarted);
        });
        assert!(quiet.is_empty());
    }
    assert_eq!(negated.iter().filter(|n| **n).count(), 9);
    assert!(!negated[9], "a 9 gets through");
}

#[test]
fn a_cancelled_attacker_is_negated_without_a_draw() {
    let mut w = hero();
    let jackal = monster(&mut w, "jackal", 11);
    w.arena.actors[jackal].is_cancelled = true;
    let pid = w.player_id;
    let said = on_tape(&mut w, &[], |w, ev| {
        assert!(w.mhitm_mgc_atk_negated(jackal, pid, true, ev));
    });
    assert!(said.is_empty(), "no message for a cancelled attacker");
}

#[test]
fn mdamageu_kills_the_hero_at_zero() {
    let mut w = hero();
    let jackal = monster(&mut w, "jackal", 11);
    let pid = w.player_id;
    w.arena.actors[pid].hp = 5;
    let said = on_tape(&mut w, &[], |w, ev| w.mdamageu(jackal, 4, ev));
    assert!(said.is_empty());
    assert_eq!(w.arena.actors[pid].hp, 1);
    assert!(w.ending.game.is_none());
    let said = on_tape(&mut w, &[], |w, ev| w.mdamageu(jackal, 1, ev));
    assert_eq!(said.first().map(String::as_str), Some("You die..."));
    assert!(w.ending.game.is_some());
}

#[test]
fn mswings_verb_draws_only_for_a_weapon_that_pierces_and_more() {
    let mut w = hero();
    let coin: Draws = &[("rn2", &[2], 0)];
    let tails: Draws = &[("rn2", &[2], 1)];
    assert_eq!(verb(&mut w, K::DAGGER, 0, false, &[]), SwingVerb::Thrusts);
    assert_eq!(
        verb(&mut w, K::LONG_SWORD, 0, false, &[]),
        SwingVerb::Swings
    );
    assert_eq!(verb(&mut w, K::KNIFE, 0, false, coin), SwingVerb::Thrusts);
    assert_eq!(verb(&mut w, K::KNIFE, 0, false, tails), SwingVerb::Swings);
    assert_eq!(
        verb(&mut w, K::KNIFE, 0, true, tails),
        SwingVerb::BashesWith
    );
    assert_eq!(verb(&mut w, K::BULLWHIP, 0, false, &[]), SwingVerb::Lashes);
    assert_eq!(verb(&mut w, K::TOWEL, 1, false, &[]), SwingVerb::Lashes);
    assert_eq!(verb(&mut w, K::TOWEL, 0, false, &[]), SwingVerb::Swings);
}

#[test]
fn u_slip_free_draws_as_c() {
    let mut w = hero();
    let jackal = monster(&mut w, "jackal", 11);
    let wrap = attack(At::Touch, Ad::Wrap);
    let slip = |w: &mut SimulationWorld, mattk: Attack, draws: Draws| {
        let mut slipped = false;
        let said = on_tape(w, draws, |w, ev| {
            slipped = w.u_slip_free(jackal, &mattk, ev)
        });
        (slipped, said)
    };
    assert_eq!(slip(&mut w, wrap, &[]), (false, vec![]), "nothing worn");
    let cloak = wear(&mut w, K::DWARVISH_CLOAK, Buc::Uncursed, WornMask::W_ARMC);
    assert_eq!(slip(&mut w, wrap, &[]), (false, vec![]), "not greased");
    w.arena.items[cloak].obj.greased = true;
    let engulf = attack(At::Engulf, Ad::Wrap);
    assert_eq!(slip(&mut w, engulf, &[]), (false, vec![]), "an engulfer");
    let name = w.xname(cloak);
    let off = format!("The jackal slips off of your greased {name}!");
    assert_eq!(
        slip(&mut w, wrap, &[("rn2", &[2], 1)]),
        (true, vec![off.clone()])
    );
    let grab = attack(At::Claw, Ad::Sticky);
    let hold = format!("The jackal grabs you, but cannot hold onto your greased {name}!");
    let worn_off = vec![hold, "The grease wears off.".to_string()];
    assert_eq!(slip(&mut w, grab, &[("rn2", &[2], 0)]), (true, worn_off));
    assert!(!w.arena.items[cloak].obj.greased);

    w.arena.items[cloak].obj.greased = true;
    w.arena.items[cloak].buc = Buc::Cursed;
    assert_eq!(
        slip(&mut w, wrap, &[("rn2", &[3], 0)]),
        (false, vec![]),
        "it holds"
    );
    let held = slip(&mut w, wrap, &[("rn2", &[3], 2), ("rn2", &[2], 1)]);
    assert_eq!(held, (true, vec![off]));

    // the helmet for a brain drain: none here
    let drain = attack(At::Tentacle, Ad::DrainInt);
    assert_eq!(slip(&mut w, drain, &[]), (false, vec![]));
    w.setworn(None, WornMask::W_ARMC);
    w.set_oc_name_known(K::OILSKIN_CLOAK, false);
    wear(&mut w, K::OILSKIN_CLOAK, Buc::Uncursed, WornMask::W_ARMC);
    let slippery = "The jackal slips off of your slippery cloak!".to_string();
    assert_eq!(slip(&mut w, wrap, &[]), (true, vec![slippery]));
}

#[test]
fn xdrainenergym_tires_a_caster_by_two_d_two() {
    let mut w = hero();
    let shaman = monster(&mut w, "kobold shaman", 11);
    let jackal = monster(&mut w, "jackal", 9);
    let said = on_tape(&mut w, &[("d", &[2, 2], 3)], |w, ev| {
        w.xdrainenergym(shaman, true, ev)
    });
    assert_eq!(said, ["The kobold shaman seems lethargic."]);
    assert_eq!(w.arena.actors[shaman].mspec_used, 3);
    let said = on_tape(&mut w, &[("d", &[2, 2], 4)], |w, ev| {
        w.xdrainenergym(shaman, false, ev)
    });
    assert!(said.is_empty());
    assert_eq!(w.arena.actors[shaman].mspec_used, 7);
    w.arena.actors[shaman].mspec_used = 20;
    assert!(on_tape(&mut w, &[], |w, ev| w.xdrainenergym(shaman, true, ev)).is_empty());
    assert!(on_tape(&mut w, &[], |w, ev| w.xdrainenergym(jackal, true, ev)).is_empty());
    assert_eq!(w.arena.actors[jackal].mspec_used, 0, "no spell, no breath");
}

#[test]
fn slept_monst_lets_the_hero_go() {
    let mut w = hero();
    let owlbear = monster(&mut w, "owlbear", 11);
    w.plight.ustuck = Some(owlbear);
    assert!(on_tape(&mut w, &[], |w, ev| w.slept_monst(owlbear, ev)).is_empty());
    assert_eq!(w.plight.ustuck, Some(owlbear), "awake, it holds on");
    w.arena.actors[owlbear].mon.msleeping = true;
    // unstuck: a hugger waits rnd(2) before it holds her again
    let wait: Draws = &[("rnd", &[2], 2)];
    let said = on_tape(&mut w, wait, |w, ev| w.slept_monst(owlbear, ev));
    assert_eq!(said, ["The owlbear's grip relaxes."]);
    assert_eq!(w.plight.ustuck, None);
}

#[test]
fn a_monster_that_saw_the_hero_resist_fire_remembers() {
    let mut w = hero();
    let near = monster(&mut w, "jackal", 9);
    let far = monster(&mut w, "jackal", 12);
    let seen =
        |w: &SimulationWorld, m: ActorId| w.arena.actors[m].mon.seen_resistance & M_SEEN_FIRE;
    on_tape(&mut w, &[], |w, _| w.monstseesu(M_SEEN_FIRE));
    assert_eq!((seen(&w, near), seen(&w, far)), (M_SEEN_FIRE, M_SEEN_FIRE));
    // a wall between the hero and `far`: it does not see her lose it
    for y in 3..=7 {
        w.level.set_tile(Coord::new_unchecked(11, y), Tile::Stone);
    }
    w.vision_recalc();
    let ring = wear(
        &mut w,
        K::RIN_FIRE_RESISTANCE,
        Buc::Uncursed,
        WornMask::W_RINGL,
    );
    on_tape(&mut w, &[], |w, _| w.setnotworn(ring));
    assert_eq!(
        (seen(&w, near), seen(&w, far)),
        (0, M_SEEN_FIRE),
        "near forgot"
    );
    // `far`, which cannot see her (m_canseeu), does not learn it
    w.arena.actors[far].mon.seen_resistance &= !M_SEEN_FIRE;
    on_tape(&mut w, &[], |w, _| w.monstseesu(M_SEEN_FIRE));
    assert_eq!((seen(&w, near), seen(&w, far)), (M_SEEN_FIRE, 0));
    w.setworn(Some(ring), WornMask::W_RINGR);
    on_tape(&mut w, &[], |w, _| w.setworn(None, WornMask::W_RINGR));
    assert_eq!(seen(&w, near), 0, "a ring taken off its hand");
    // swallowed, the hero is seen by none
    w.plight.uswallow = true;
    on_tape(&mut w, &[], |w, _| w.monstseesu(M_SEEN_FIRE));
    assert_eq!(seen(&w, near), 0);
}
