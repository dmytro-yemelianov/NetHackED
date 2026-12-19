//! M5b C1: the spells a monster casts at the hero (C mcastu.c `mcast_*`,
//! `touch_of_death`, `death_inflicted_by`; do_wear.c `destroy_arm`; sit.c
//! `rndcurse`), each on C's draws.

use nethacked_arena::ActorSpecies;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as Pm, Prop, WornMask};
use nethacked_sim::mon_types::MAttk;
use nethacked_sim::{Attr, Buc};

use crate::cast_tests::{cast, caster};
use crate::elements_tests::{carry, draw};

/// Gives the hero a property (C `E<name>`, as from a ring).
fn grant(w: &mut nethacked_sim::SimulationWorld, p: Prop) {
    w.hero_props.get_mut(p).extrinsic = WornMask::W_RINGL.bits();
}

fn hp(w: &nethacked_sim::SimulationWorld) -> u32 {
    w.arena.actors[w.player_id].hp
}

/// A level-10 kobold shaman's spell of level `spellval`, cast at her with
/// `rn2(100)` 50 and `d(6, 6)` = `dmg`, then `more`.
fn wizard(
    spellval: i64,
    dmg: i64,
    more: &[(&str, &[i64], i64)],
) -> Vec<nethacked_sim::oracle::Draw> {
    let mut tape = vec![
        draw("rn2", &[10], spellval),
        draw("rn2", &[100], 50),
        draw("d", &[6, 6], dmg),
    ];
    tape.extend(more.iter().map(|&(f, a, r)| draw(f, a, r)));
    tape
}

/// C mcast_psi_bolt (mcastu.c:597): magic resistance halves the damage, and
/// the line names how much it hurts.
#[test]
fn psi_bolt_halves_for_antimagic_and_names_its_pain() {
    for (antimagic, line, lost) in [
        (false, "Your head suddenly aches very painfully!", 21),
        (true, "Your head suddenly aches painfully!", 11),
    ] {
        let (mut w, mon) = caster(Pm::KOBOLD_SHAMAN, 10);
        if antimagic {
            grant(&mut w, Prop::Antimagic);
        }
        let (hit, said) = cast(&mut w, mon, (true, true), wizard(0, 21, &[]));
        assert_eq!(
            (hit, said[1].as_str(), 200 - hp(&w)),
            (MAttk::HIT, line, lost)
        );
    }
}

/// C mcast_open_wounds (mcastu.c:622): the line by the damage.
#[test]
fn open_wounds_by_damage() {
    for (dmg, line) in [
        (5, "Your skin itches badly for a moment."),
        (10, "Wounds appear on your body!"),
        (20, "Severe wounds appear on your body!"),
        (21, "Your body is covered with painful wounds!"),
    ] {
        let (mut w, mon) = caster(Pm::CLERIC, 10);
        let tape = vec![
            draw("rn2", &[10], 0),
            draw("rn2", &[100], 50),
            draw("d", &[6, 6], dmg),
        ];
        let (_, said) = cast(&mut w, mon, (true, true), tape);
        assert_eq!((said[1].as_str(), 200 - hp(&w)), (line, dmg as u32));
    }
}

/// C mcast_stun_you (mcastu.c:503): `d(Dex < 12 ? 6 : 4, 4)` more turns of
/// stun, and the line knows she was stunned.
#[test]
fn stun_adds_to_the_timeout() {
    let (mut w, mon) = caster(Pm::KOBOLD_SHAMAN, 10);
    w.hero.afflictions.transient.stunned = 5;
    let n = if w.acurr(Attr::Dex) < 12 { 6 } else { 4 };
    let (_, said) = cast(
        &mut w,
        mon,
        (true, true),
        wizard(3, 10, &[("d", &[n, 4], 9)]),
    );
    assert_eq!(said[1], "You struggle to keep your balance.");
    assert_eq!((w.hero.afflictions.transient.stunned, hp(&w)), (14, 200));
}

/// C mcast_paralyze (mcastu.c:746): `4 + m_lev` turns, which are also the
/// damage; free action makes it one.
#[test]
fn paralyze_for_four_plus_level() {
    let (mut w, mon) = caster(Pm::CLERIC, 10);
    let tape = vec![
        draw("rn2", &[10], 4),
        draw("rn2", &[100], 50),
        draw("d", &[6, 6], 10),
    ];
    let (_, said) = cast(&mut w, mon, (true, true), tape);
    assert_eq!(said[1], "You are frozen in place!");
    assert_eq!((w.hero.afflictions.transient.helpless, hp(&w)), (14, 186));
    // mcastu.c:765
    assert_eq!(w.multi_reason(), Some("paralyzed by a monster"));
}

/// F48, C mcast_paralyze (mcastu.c:750-755): free action stiffens her for
/// one turn (and one point).
#[test]
fn a_free_action_hero_stiffens_briefly() {
    let (mut w, mon) = caster(Pm::CLERIC, 10);
    grant(&mut w, Prop::FreeAction);
    let tape = vec![
        draw("rn2", &[10], 4),
        draw("rn2", &[100], 50),
        draw("d", &[6, 6], 10),
    ];
    let (_, said) = cast(&mut w, mon, (true, true), tape);
    assert_eq!(said[1], "You stiffen briefly.");
    assert_eq!((w.hero.afflictions.transient.helpless, hp(&w)), (1, 199));
}

/// C mcast_geyser (mcastu.c:522): `d(8, 6)` that half physical damage
/// halves; `rn2(5)` asks spell_would_be_useless twice.
#[test]
fn geyser_is_physical() {
    let (mut w, mon) = caster(Pm::CLERIC, 14);
    grant(&mut w, Prop::HalfPhdam);
    let tape = vec![
        draw("rn2", &[14], 13),
        draw("rn2", &[5], 1),
        draw("rn2", &[5], 1),
        draw("rn2", &[140], 50),
        draw("d", &[8, 6], 20),
        draw("d", &[8, 6], 30),
    ];
    let (_, said) = cast(&mut w, mon, (true, true), tape);
    assert_eq!(said[1], "A sudden geyser slams into you from nowhere!");
    assert_eq!(hp(&w), 185);
}

/// C mcast_fire_pillar (mcastu.c:538): `d(8, 6)` burns her, her pack
/// (destroy_items) and what lies at her feet (mon_spell_hits_spot).
#[test]
fn fire_pillar_burns_the_pack_and_the_floor() {
    let (mut w, mon) = caster(Pm::CLERIC, 14);
    let pack = carry(&mut w, K::SCR_LIGHT, 20);
    let here = w.hero_coord();
    let floor = crate::cast_tests::drop_stack(&mut w, here, K::SCR_LIGHT, 20);
    let tape = vec![
        draw("rn2", &[14], 12),
        draw("rn2", &[140], 50),
        draw("d", &[8, 6], 20),
        draw("d", &[8, 6], 30),
    ];
    w.attach_open_tape(tape);
    let a = crate::cast_tests::magc(&w, mon);
    let mut events = Vec::new();
    assert_eq!(w.castmu(mon, &a, true, true, &mut events), MAttk::HIT);
    assert_eq!(w.tape_taken(), 4);
    let said = crate::elements_tests::lines(&events);
    assert_eq!(said[1], "A pillar of fire strikes all around you!");
    let left =
        |w: &nethacked_sim::SimulationWorld, id| w.arena.items.get(id).map_or(0, |i| i.quantity);
    assert!(left(&w, pack) < 20 && left(&w, floor) < 20, "{said:?}");
    assert!(hp(&w) <= 170);
}

/// C mcast_lightning (mcastu.c:567): reflection turns the bolt (and names
/// the amulet), after its `d(8, 6)` is drawn.
#[test]
fn lightning_bounces_off_reflection() {
    let (mut w, mon) = caster(Pm::CLERIC, 14);
    w.hero_props.get_mut(Prop::Reflecting).extrinsic = WornMask::W_AMUL.bits();
    let tape = vec![
        draw("rn2", &[14], 11),
        draw("rn2", &[140], 50),
        draw("d", &[8, 6], 20),
        draw("rn2", &[19], 0), // makeknown: exercise(A_WIS, TRUE)
        draw("d", &[8, 6], 25),
    ];
    let (_, said) = cast(&mut w, mon, (true, true), tape);
    assert_eq!(
        said[1..],
        [
            "A bolt of lightning strikes down at you from above!",
            "It bounces off your medallion."
        ]
    );
    assert_eq!(hp(&w), 200);
}

/// C destroy_arm (do_wear.c:3278): `rn2(4) + 1` hits on worn armor that
/// `rn2(<count>)` picks among suit, cloak, ...; here one hit on the cloak.
#[test]
fn destroy_armor_takes_the_cloak_first() {
    let (mut w, mon) = caster(Pm::KOBOLD_SHAMAN, 10);
    let suit = carry(&mut w, K::LEATHER_ARMOR, 1);
    let cloak = carry(&mut w, K::ORCISH_CLOAK, 1);
    w.setworn(Some(suit), WornMask::W_ARM);
    w.setworn(Some(cloak), WornMask::W_ARMC);
    let (_, said) = cast(
        &mut w,
        mon,
        (true, true),
        wizard(8, 10, &[("rn2", &[4], 0), ("rn2", &[2], 1)]),
    );
    assert!(
        said[1].starts_with("Your ") && said[1].ends_with(" smoulders!"),
        "{said:?}"
    );
    assert_eq!(
        (w.arena.items[cloak].erosion, w.arena.items[suit].erosion),
        (1, 0)
    );
}

/// GR9-10, C mcast_weaken_you (mcastu.c:466): Strength lost below the
/// minimum costs hit points, and the death names the caster.
#[test]
fn weaken_you_names_the_caster_at_death() {
    let (mut w, mon) = caster(Pm::KOBOLD_SHAMAN, 10);
    w.progress.attr_base[0] = 3;
    w.arena.actors[w.player_id].hp = 2;
    w.attach_open_tape(wizard(6, 10, &[("rnd", &[4], 1), ("rn2", &[4], 0)]));
    let a = crate::cast_tests::magc(&w, mon);
    let mut events = Vec::new();
    w.castmu(mon, &a, true, true, &mut events);
    assert_eq!(w.tape_taken(), 5);
    assert_eq!(
        w.killer_text().as_deref(),
        Some("killed by strength loss inflicted by a kobold shaman")
    );
}

/// C touch_of_death (mcastu.c:323): `50 + d(8, 6)` of which half comes off
/// the maximum, and what the drop took already off the damage.
#[test]
fn touch_of_death_drains_the_maximum() {
    let (mut w, mon) = caster(Pm::MASTER_LICH, 21);
    let tape = vec![
        draw("rn2", &[21], 20),
        draw("rn2", &[210], 50),
        draw("d", &[11, 6], 30),
        draw("rn2", &[21], 13),
        draw("d", &[8, 6], 30),
    ];
    let (_, said) = cast(&mut w, mon, (true, true), tape);
    assert!(said[1].ends_with("using the touch of death!"), "{said:?}");
    assert_eq!(said[2], "You feel drained...");
    let u = &w.arena.actors[w.player_id];
    assert_eq!((u.hp, u.max_hp), (120, 160));
}

/// C death_inflicted_by (mcastu.c:358): "the" for a unique that is no
/// name, nothing for a name, and the true form of a shape changer.
#[test]
fn death_inflicted_by_names_a_unique_with_the_and_a_shifter_with_imitating() {
    let (mut w, shaman) = caster(Pm::KOBOLD_SHAMAN, 10);
    let at = |x| nethacked_types::Coord::new_unchecked(x, 12);
    let oracle = crate::cast_tests::spawn(&mut w, Pm::ORACLE, at(10));
    let medusa = crate::cast_tests::spawn(&mut w, Pm::MEDUSA, at(12));
    let lich = crate::cast_tests::spawn(&mut w, Pm::LICH, at(14));
    w.arena.actors[lich].mon.cham = Some(ActorSpecies::Vanilla(Pm::CHAMELEON.c_name().into()));
    let by =
        |w: &mut nethacked_sim::SimulationWorld, m| w.death_inflicted_by("the touch of death", m);
    assert_eq!(by(&mut w, None), "the touch of death");
    assert_eq!(
        by(&mut w, Some(shaman)),
        "the touch of death inflicted by a kobold shaman"
    );
    assert_eq!(
        by(&mut w, Some(oracle)),
        "the touch of death inflicted by the Oracle"
    );
    assert_eq!(
        by(&mut w, Some(medusa)),
        "the touch of death inflicted by Medusa"
    );
    assert_eq!(
        by(&mut w, Some(lich)),
        "the touch of death inflicted by a chameleon imitating a lich"
    );
}

/// C rndcurse (sit.c:569): `rnd(6)` picks of `rnd(<pack>)`; a blessed
/// object loses its blessing, an uncursed one is cursed.
#[test]
fn curse_items_unblesses_a_blessed_item_before_cursing() {
    let (mut w, mon) = caster(Pm::KOBOLD_SHAMAN, 11);
    let potion = carry(&mut w, K::POT_WATER, 1);
    w.arena.items[potion].buc = Buc::Blessed;
    for buc in [Buc::Uncursed, Buc::Cursed] {
        w.arena.actors[mon].mspec_used = 0;
        let tape = vec![
            draw("rn2", &[11], 10),
            draw("rn2", &[110], 50),
            draw("d", &[6, 6], 10),
            draw("rnd", &[6], 1),
            draw("rnd", &[1], 1),
        ];
        let (_, said) = cast(&mut w, mon, (true, true), tape);
        assert_eq!(
            said[1..],
            [
                "You feel as if you need some help.",
                "You feel a malignant aura surround you."
            ]
        );
        assert_eq!(w.arena.items[potion].buc, buc);
    }
}

/// C mcast_insects (mcastu.c:645): with every ant gone, `mkclass(S_ANT)`
/// fails and the caster makes snakes of sticks.
#[test]
fn insects_fall_back_to_snakes() {
    let (mut w, mon) = caster(Pm::CLERIC, 10);
    w.genocide_registry.genocided_classes.insert('a');
    let before: Vec<_> = w.fmon();
    w.attach_open_tape(vec![
        draw("rn2", &[10], 8),
        draw("rn2", &[100], 50),
        draw("d", &[6, 6], 10),
    ]);
    let a = crate::cast_tests::magc(&w, mon);
    let mut events = Vec::new();
    w.castmu(mon, &a, true, true, &mut events);
    let said = crate::elements_tests::lines(&events);
    assert!(
        said[1].ends_with("transforms a clump of sticks into snakes!"),
        "{said:?}"
    );
    let made: Vec<_> = w
        .fmon()
        .into_iter()
        .filter(|m| !before.contains(m))
        .collect();
    let class = |m| {
        w.ruleset
            .monster_for_actor(&w.arena.actors[m])
            .map(|d| d.glyph)
    };
    assert!(!made.is_empty() && made.iter().all(|&m| class(m) == Some('S')));
}

/// C mcast_insects (mcastu.c:681-685): a blind hero sees neither the caster
/// nor what comes, and hears it.
#[test]
fn an_unseen_caster_is_heard_summoning() {
    let (mut w, mon) = caster(Pm::CLERIC, 10);
    w.hero.afflictions.transient.blinded = 100;
    w.vision_recalc();
    w.attach_open_tape(vec![
        draw("rn2", &[10], 8),
        draw("rn2", &[100], 50),
        draw("d", &[6, 6], 10),
    ]);
    let a = crate::cast_tests::magc(&w, mon);
    let mut events = Vec::new();
    w.castmu(mon, &a, true, true, &mut events);
    let said = crate::elements_tests::lines(&events);
    assert_eq!(said, ["You hear someone summoning insects."]);
}
