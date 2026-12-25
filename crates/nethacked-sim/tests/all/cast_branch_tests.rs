//! M5b C1: the branches of a monster's spells that no `cast-*` trace takes
//! (tests/oracle/coverage.tsv), each written from C.

use nethacked_core::engraving::{Engraving, EngravingMedium};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as Pm, Prop, WornMask};
use nethacked_sim::mon_types::MAttk;
use nethacked_sim::oracle::Draw;
use nethacked_sim::{Buc, SimulationWorld};
use nethacked_types::{Attack, AttackType, DamageType};

use crate::cast_tests::{cast, caster, magc};
use crate::elements_tests::{carry, draw, lines};

fn grant(w: &mut SimulationWorld, p: Prop) {
    w.hero_props.get_mut(p).extrinsic = WornMask::W_RINGL.bits();
}

fn hp(w: &SimulationWorld) -> u32 {
    w.arena.actors[w.player_id].hp
}

fn tape(draws: &[(&str, &[i64], i64)]) -> Vec<Draw> {
    draws.iter().map(|&(f, a, r)| draw(f, a, r)).collect()
}

/// `castmu` of `attack` (not a spell list) on `draws`, the world's after.
fn cast_typed(
    w: &mut SimulationWorld,
    attack: Attack,
    draws: &[(&str, &[i64], i64)],
) -> Vec<String> {
    let mon = w.fmon().into_iter().next().expect("the caster");
    w.attach_open_tape(tape(draws));
    let mut events = Vec::new();
    assert_eq!(w.castmu(mon, &attack, true, true, &mut events), MAttk::HIT);
    assert_eq!(w.tape_taken(), draws.len());
    lines(&events)
}

fn magic(ad: DamageType) -> Attack {
    Attack {
        at: AttackType::Magic,
        ad,
        n: 0,
        d: 0,
    }
}

/// C castmu (mcastu.c:253-281): a fire or frost cast hurts `d(ml/2+1, 6)`
/// unless she resists; no spell list, so no rest is charged.
#[test]
fn fire_and_frost_casts_hurt_unless_resisted() {
    for (ad, prop, line) in [
        (
            DamageType::Fire,
            Prop::FireRes,
            "You're enveloped in flames.",
        ),
        (DamageType::Cold, Prop::ColdRes, "You're covered in frost."),
    ] {
        for resists in [false, true] {
            let (mut w, mon) = caster(Pm::KOBOLD_SHAMAN, 10);
            w.hero_props.get_mut(prop).intrinsic = 0;
            if resists {
                grant(&mut w, prop);
            }
            let said = cast_typed(
                &mut w,
                magic(ad),
                &[("rn2", &[100], 50), ("d", &[6, 6], 12)],
            );
            assert_eq!(said[1], line);
            let resisted = said
                .get(2)
                .is_some_and(|l| l == "But you resist the effects.");
            assert_eq!(
                (resisted, hp(&w)),
                (resists, if resists { 200 } else { 188 })
            );
            assert_eq!(w.arena.actors[mon].mspec_used, 0);
        }
    }
}

/// C castmu (mcastu.c:282-295), zap.c mon_spell_hits_spot: a shower of
/// missiles draws its own `d(ml/2+1, 6)`, bounces off magic resistance,
/// and wipes `len + d(6, 6)` of the engraving underfoot.
#[test]
fn a_shower_of_missiles_bounces_off_magic_resistance_and_scuffs_the_floor() {
    let (mut w, _) = caster(Pm::KOBOLD_SHAMAN, 10);
    let here = w.hero_coord();
    w.level
        .engravings
        .insert(here, Engraving::new("Elbereth", EngravingMedium::Dust));
    let draws: &[(&str, &[i64], i64)] = &[
        ("rn2", &[100], 50),
        ("d", &[6, 6], 12),
        ("d", &[6, 6], 9),
        ("d", &[6, 6], 6),
    ];
    let said = cast_typed(&mut w, magic(DamageType::MagicMissile), draws);
    assert_eq!(
        (said[1].as_str(), hp(&w)),
        ("You are hit by a shower of missiles!", 191)
    );
    assert_ne!(
        w.level.engravings.get(&here).map(|e| e.text.as_str()),
        Some("Elbereth")
    );
    let (mut w, _) = caster(Pm::KOBOLD_SHAMAN, 10);
    grant(&mut w, Prop::Antimagic);
    let said = cast_typed(
        &mut w,
        magic(DamageType::MagicMissile),
        &[("rn2", &[100], 50), ("d", &[6, 6], 12)],
    );
    assert_eq!(said[2..], ["The missiles bounce off!"]);
    assert_eq!(hp(&w), 200);
}

/// C castmu (mcastu.c:244), mcast_psi_bolt (mcastu.c:609-619): half spell
/// damage halves the cast, and each band of damage has its line.
#[test]
fn psi_bolt_lines_by_damage_and_half_spell_damage() {
    for (half, dmg, line, lost) in [
        (false, 10, "Your brain is on fire!", 10),
        (false, 20, "Your head suddenly aches painfully!", 20),
        (true, 21, "Your head suddenly aches painfully!", 11),
    ] {
        let (mut w, mon) = caster(Pm::KOBOLD_SHAMAN, 10);
        if half {
            grant(&mut w, Prop::HalfSpdam);
        }
        let t = tape(&[("rn2", &[10], 0), ("rn2", &[100], 50), ("d", &[6, 6], dmg)]);
        let (_, said) = cast(&mut w, mon, (true, true), t);
        assert_eq!((said[1].as_str(), 200 - hp(&w)), (line, lost));
    }
}

/// C m_cure_self (mcastu.c:308): a hurt caster heals `d(3, 6)`.
#[test]
fn a_hurt_caster_cures_itself() {
    let (mut w, mon) = caster(Pm::KOBOLD_SHAMAN, 10);
    (w.arena.actors[mon].hp, w.arena.actors[mon].max_hp) = (1, 40);
    let t = tape(&[
        ("rn2", &[10], 1),
        ("rn2", &[100], 50),
        ("d", &[6, 6], 7),
        ("d", &[3, 6], 10),
    ]);
    let (_, said) = cast(&mut w, mon, (true, true), t);
    assert_eq!(
        said,
        [
            "The kobold shaman casts a spell!",
            "The kobold shaman looks better."
        ]
    );
    assert_eq!((w.arena.actors[mon].hp, hp(&w)), (11, 200));
}

/// C mcast_confuse_you (mcastu.c:771): `m_lev` more turns of confusion.
#[test]
fn confuse_you_adds_the_level_and_says_more() {
    let (mut w, mon) = caster(Pm::CLERIC, 10);
    let t = || tape(&[("rn2", &[10], 2), ("rn2", &[100], 50), ("d", &[6, 6], 10)]);
    for (line, turns) in [("You feel confused!", 10), ("You feel more confused!", 20)] {
        w.arena.actors[mon].mspec_used = 0;
        let (_, said) = cast(&mut w, mon, (true, true), t());
        assert_eq!(
            (said[1].as_str(), w.hero.afflictions.transient.confused),
            (line, turns)
        );
    }
    let (mut w, mon) = caster(Pm::CLERIC, 10);
    grant(&mut w, Prop::Antimagic);
    let (_, said) = cast(&mut w, mon, (true, true), t());
    assert_eq!(
        (said[1].as_str(), w.hero.afflictions.transient.confused),
        ("You feel momentarily dizzy.", 0)
    );
}

/// C mcast_blind_you (mcastu.c:729): scales for 200 turns, 100 with half
/// spell damage.
#[test]
fn blind_you_covers_the_eyes_with_scales() {
    for (half, turns) in [(false, 200), (true, 100)] {
        let (mut w, mon) = caster(Pm::CLERIC, 10);
        if half {
            grant(&mut w, Prop::HalfSpdam);
        }
        let t = tape(&[("rn2", &[10], 6), ("rn2", &[100], 50), ("d", &[6, 6], 10)]);
        let (_, said) = cast(&mut w, mon, (true, true), t);
        assert_eq!(
            (said[1].as_str(), w.hero.afflictions.transient.blinded),
            ("Scales cover your eyes!", turns)
        );
    }
}

/// C mcast_disappear (mcastu.c:489).
#[test]
fn a_caster_disappears() {
    let (mut w, mon) = caster(Pm::KOBOLD_SHAMAN, 10);
    let t = tape(&[("rn2", &[10], 4), ("rn2", &[100], 50), ("d", &[6, 6], 10)]);
    let (_, said) = cast(&mut w, mon, (true, true), t);
    assert_eq!(said[1], "The kobold shaman suddenly disappears!");
    assert!(w.arena.actors[mon].mon.minvis);
}

/// C mcast_death_touch (mcastu.c:390-409): `rn2(m_lev) > 12` or it fails;
/// magic resistance spares her without the draw (and makes the spell
/// useless on `!rn2(2)`, asked twice).
#[test]
fn the_touch_of_death_fails_on_luck_or_magic_resistance() {
    let (mut w, mon) = caster(Pm::MASTER_LICH, 21);
    let t = tape(&[
        ("rn2", &[21], 20),
        ("rn2", &[210], 50),
        ("d", &[11, 6], 30),
        ("rn2", &[21], 12),
    ]);
    let (_, said) = cast(&mut w, mon, (true, true), t);
    assert_eq!(said[2], "Lucky for you, it didn't work!");
    let (mut w, mon) = caster(Pm::MASTER_LICH, 21);
    grant(&mut w, Prop::Antimagic);
    let t = tape(&[
        ("rn2", &[21], 20),
        ("rn2", &[2], 1),
        ("rn2", &[2], 1),
        ("rn2", &[210], 50),
        ("d", &[11, 6], 30),
    ]);
    let (_, said) = cast(&mut w, mon, (true, true), t);
    assert_eq!(
        (said[2].as_str(), hp(&w)),
        ("Lucky for you, it didn't work!", 200)
    );
}

/// C mcast_death_touch (mcastu.c:396-398): a hallucinating hero is spared;
/// `mhe` draws her a random pronoun (pronoun_gender's `rn2(4)`), and the
/// spell is useless on `!rn2(2)`, asked twice.
#[test]
fn a_hallucinating_hero_has_an_out_of_body_experience() {
    let (mut w, mon) = caster(Pm::MASTER_LICH, 21);
    w.hero.afflictions.transient.hallucinating = 100;
    let t = tape(&[
        ("rn2", &[21], 20),
        ("rn2", &[2], 1),
        ("rn2", &[2], 1),
        ("rn2", &[210], 50),
        ("d", &[11, 6], 30),
        ("rn2", &[4], 1),
        ("rn2", &[21], 13),
    ]);
    let (_, said) = cast(&mut w, mon, (true, true), t);
    assert_eq!(
        said[1..],
        [
            "Oh no, she's using the touch of death!",
            "You have an out of body experience."
        ]
    );
    assert_eq!(hp(&w), 200);
}

/// C mcast_open_wounds (mcastu.c:626-632), mcast_stun_you (mcastu.c:506-
/// 516), mcast_weaken_you (mcastu.c:468-479), mcast_destroy_armor
/// (mcastu.c:452-457), mcast_paralyze (mcastu.c:760): magic resistance
/// and half spell damage.
#[test]
fn magic_resistance_and_half_spell_damage_soften_the_spells() {
    let w10 = |s, dmg, more: &[(&str, &[i64], i64)]| {
        let mut t = tape(&[("rn2", &[10], s), ("rn2", &[100], 50), ("d", &[6, 6], dmg)]);
        t.extend(tape(more));
        t
    };
    let run = |species, prop: Option<Prop>, t: Vec<Draw>| {
        let (mut w, mon) = caster(species, 10);
        if let Some(p) = prop {
            grant(&mut w, p);
        }
        let (_, said) = cast(&mut w, mon, (true, true), t);
        (w, said[1].clone())
    };
    let (w, l) = run(Pm::CLERIC, Some(Prop::Antimagic), w10(0, 21, &[]));
    assert_eq!(
        (l.as_str(), hp(&w)),
        ("Severe wounds appear on your body!", 189)
    );
    let (w, l) = run(Pm::KOBOLD_SHAMAN, Some(Prop::Antimagic), w10(3, 10, &[]));
    assert_eq!(
        (l.as_str(), w.hero.afflictions.transient.stunned),
        ("You feel momentarily disoriented.", 1)
    );
    let n = if run(Pm::KOBOLD_SHAMAN, None, w10(0, 3, &[]))
        .0
        .acurr(nethacked_sim::Attr::Dex)
        < 12
    {
        6
    } else {
        4
    };
    let (w, l) = run(
        Pm::KOBOLD_SHAMAN,
        Some(Prop::HalfSpdam),
        w10(3, 10, &[("d", &[n, 4], 9)]),
    );
    assert_eq!(
        (l.as_str(), w.hero.afflictions.transient.stunned),
        ("You reel...", 5)
    );
    let (w, l) = run(Pm::KOBOLD_SHAMAN, Some(Prop::Antimagic), w10(6, 10, &[]));
    assert_eq!(
        (l.as_str(), hp(&w)),
        ("You feel momentarily weakened.", 200)
    );
    let (w, l) = run(
        Pm::KOBOLD_SHAMAN,
        Some(Prop::HalfSpdam),
        w10(6, 10, &[("rnd", &[2], 1)]),
    );
    assert_eq!(l, "You suddenly feel weaker!", "{}", hp(&w));
    let (_, l) = run(Pm::KOBOLD_SHAMAN, Some(Prop::Antimagic), w10(8, 10, &[]));
    assert_eq!(l, "A field of force surrounds you!");
    let (_, l) = run(Pm::KOBOLD_SHAMAN, None, w10(8, 10, &[("rn2", &[4], 0)]));
    assert_eq!(l, "Your skin itches.");
    let (w, l) = run(Pm::CLERIC, Some(Prop::HalfSpdam), w10(4, 10, &[]));
    assert_eq!(
        (l.as_str(), w.hero.afflictions.transient.helpless, hp(&w)),
        ("You are frozen in place!", 7, 193)
    );
}

/// C rndcurse (sit.c:569): Magicbane absorbs it on `rn2(20)`; magic
/// resistance cuts the picks to `rnd(3)`; gold is passed over and a cursed
/// pick is spent.
#[test]
fn magicbane_and_magic_resistance_blunt_the_curse() {
    let (mut w, mon) = caster(Pm::KOBOLD_SHAMAN, 11);
    let blade = carry(&mut w, K::ATHAME, 1);
    w.arena.items[blade].artifact_id = Some("ART_MAGICBANE".into());
    w.setworn(Some(blade), WornMask::W_WEP);
    let t = tape(&[
        ("rn2", &[11], 10),
        ("rn2", &[110], 50),
        ("d", &[6, 6], 10),
        ("rn2", &[20], 5),
    ]);
    let (_, said) = cast(&mut w, mon, (true, true), t);
    assert_eq!(
        said[2],
        "You feel a malignant aura surround the magic-absorbing blade."
    );
    assert_eq!(w.arena.items[blade].buc, Buc::Uncursed);
    let (mut w, mon) = caster(Pm::KOBOLD_SHAMAN, 11);
    grant(&mut w, Prop::Antimagic);
    carry(&mut w, K::GOLD_PIECE, 10);
    let potion = carry(&mut w, K::POT_WATER, 1);
    let scroll = carry(&mut w, K::SCR_LIGHT, 1);
    w.arena.items[potion].buc = Buc::Cursed;
    let order = w
        .invent()
        .into_iter()
        .filter(|&i| i == potion || i == scroll)
        .collect::<Vec<_>>();
    let (first, second) = (
        order.iter().position(|&i| i == potion).unwrap() as i64 + 1,
        0,
    );
    let second = if first == 1 { 2 } else { 1 } + second;
    let t = tape(&[
        ("rn2", &[11], 10),
        ("rn2", &[110], 50),
        ("d", &[6, 6], 10),
        ("rnd", &[3], 2),
        ("rnd", &[2], first),
        ("rnd", &[2], second),
    ]);
    let (_, said) = cast(&mut w, mon, (true, true), t);
    assert_eq!(said[2], "You feel a malignant aura surround you.");
    assert_eq!(
        (w.arena.items[potion].buc, w.arena.items[scroll].buc),
        (Buc::Cursed, Buc::Cursed)
    );
}

/// C cursetxt (mcastu.c:65-77): a resting caster curses toward where it
/// thinks she is: her general direction when she is invisible to it, her
/// image when displaced.
#[test]
fn a_resting_caster_curses_where_it_thinks_she_is() {
    for (prop, line) in [
        (
            Prop::Invis,
            "The kobold shaman points and curses in your general direction.",
        ),
        (
            Prop::Displaced,
            "The kobold shaman points and curses at your displaced image.",
        ),
    ] {
        let (mut w, mon) = caster(Pm::KOBOLD_SHAMAN, 10);
        grant(&mut w, prop);
        let m = &mut w.arena.actors[mon];
        (m.mspec_used, m.mon.mux) = (1, 19);
        let (hit, said) = cast(&mut w, mon, (true, true), tape(&[("rn2", &[10], 0)]));
        assert_eq!((hit, said), (MAttk::MISS, vec![line.to_string()]));
    }
}

/// C spell_would_be_useless (mcastu.c:930-977): a geyser on `!rn2(5)`, the
/// touch of death against magic resistance on `!rn2(2)`, aggravation
/// without aggravatables unless `!rn2(100)`, and a cure at full health are
/// passed over for the next spell down (cursetxt says which kind).
#[test]
fn a_useless_spell_gives_way_to_the_next_one_down() {
    let curse = |species, level, prop: Option<Prop>, draws: &[(&str, &[i64], i64)]| {
        let (mut w, mon) = caster(species, level);
        if let Some(p) = prop {
            grant(&mut w, p);
        }
        w.arena.actors[mon].mspec_used = 1;
        let (_, said) = cast(&mut w, mon, (true, true), tape(draws));
        said[0]
            .split_once(" points ")
            .map(|(_, s)| s.to_string())
            .unwrap()
    };
    let (at, around) = ("at you, then curses.", "all around, then curses.");
    assert_eq!(
        curse(
            Pm::CLERIC,
            14,
            None,
            &[("rn2", &[14], 13), ("rn2", &[5], 0)]
        ),
        at
    );
    let death: &[(&str, &[i64], i64)] = &[("rn2", &[21], 20), ("rn2", &[2], 0)];
    assert_eq!(
        curse(Pm::MASTER_LICH, 21, Some(Prop::Antimagic), death),
        around
    );
    assert_eq!(
        curse(
            Pm::KOBOLD_SHAMAN,
            14,
            None,
            &[("rn2", &[14], 13), ("rn2", &[100], 7)]
        ),
        at
    );
    let aggravate: &[(&str, &[i64], i64)] =
        &[("rn2", &[14], 13), ("rn2", &[100], 0), ("rn2", &[100], 0)];
    assert_eq!(curse(Pm::KOBOLD_SHAMAN, 14, None, aggravate), around);
    assert_eq!(curse(Pm::KOBOLD_SHAMAN, 10, None, &[("rn2", &[10], 1)]), at);
}

/// C mcast_spell (mcastu.c:826-829): aggravation.
#[test]
fn aggravation_tells_her_monsters_are_aware() {
    let (mut w, mon) = caster(Pm::KOBOLD_SHAMAN, 14);
    let t = tape(&[
        ("rn2", &[14], 13),
        ("rn2", &[100], 0),
        ("rn2", &[100], 0),
        ("rn2", &[140], 50),
        ("d", &[8, 6], 10),
    ]);
    let (_, said) = cast(&mut w, mon, (true, true), t);
    assert_eq!(
        said,
        [
            "The kobold shaman casts a spell!",
            "You feel that monsters are aware of your presence."
        ]
    );
}

/// A level-10 cleric's insects (`rn2(10)` 8), the world's draws after.
fn insects(w: &mut SimulationWorld, mon: nethacked_arena::ActorId) -> Vec<String> {
    w.attach_open_tape(tape(&[
        ("rn2", &[10], 8),
        ("rn2", &[100], 50),
        ("d", &[6, 6], 10),
    ]));
    let a = magc(w, mon);
    let mut events = Vec::new();
    w.castmu(mon, &a, true, true, &mut events);
    lines(&events)
}

/// C mcast_insects (mcastu.c:686-717): what she is told of an unseen
/// caster whose insects she sees, of a seen one's that fail, and of insects
/// summoned where the caster thinks she is.
#[test]
fn insects_lines_follow_what_she_sees() {
    let (mut w, mon) = caster(Pm::CLERIC, 10);
    w.arena.actors[mon].mon.minvis = true;
    w.hero_props.get_mut(Prop::SeeInvis).intrinsic = 0;
    let said = insects(&mut w, mon);
    assert!(
        said.last()
            .unwrap()
            .starts_with("You hear someone summoning something, and "),
        "{said:?}"
    );
    let (mut w, mon) = caster(Pm::CLERIC, 10);
    crate::cast_tests::genocide_class(&mut w, 'a');
    crate::cast_tests::genocide_class(&mut w, 'S');
    let said = insects(&mut w, mon);
    assert!(
        said[1].ends_with(" casts at a clump of sticks, but nothing happens."),
        "{said:?}"
    );
    for (prop, end) in [
        (Prop::Invis, " around a spot near you!"),
        (Prop::Displaced, " around your displaced image!"),
    ] {
        let (mut w, mon) = caster(Pm::CLERIC, 10);
        grant(&mut w, prop);
        w.arena.actors[mon].mon.mux = 19;
        let said = insects(&mut w, mon);
        assert!(
            said.last()
                .unwrap()
                .ends_with(&format!("summons insects{end}")),
            "{said:?}"
        );
    }
}

/// C make_confused (potion.c:89): the end of confusion is said unless she
/// is unconscious.
#[test]
fn the_end_of_confusion_is_said_when_awake() {
    let (mut w, _) = caster(Pm::KOBOLD_SHAMAN, 1);
    for (asleep, said) in [(true, 0), (false, 1)] {
        w.hero.afflictions.transient.confused = 5;
        w.hero.afflictions.transient.helpless = u32::from(asleep) * 3;
        w.moveloop.usleep = u64::from(asleep);
        let mut events = Vec::new();
        w.make_confused(0, true, &mut events);
        assert_eq!(lines(&events).len(), said);
        assert_eq!(w.hero.afflictions.transient.confused, 0);
    }
}

/// C make_blinded (potion.c:261-327): darkness falls and lifts; under a
/// blindfold the eyes twitch and itch.
#[test]
fn blindness_lines_follow_her_sight() {
    let (mut w, _) = caster(Pm::KOBOLD_SHAMAN, 1);
    let said = |w: &mut SimulationWorld, t| {
        let mut events = Vec::new();
        w.make_blinded(t, true, &mut events);
        lines(&events)
    };
    assert_eq!(said(&mut w, 50), ["A cloud of darkness falls upon you."]);
    assert_eq!(said(&mut w, 0), ["You can see again."]);
    w.hero_props.get_mut(Prop::Blinded).extrinsic = WornMask::W_TOOL.bits();
    assert_eq!(said(&mut w, 50), ["Your eyes momentarily twitch."]);
    assert_eq!(said(&mut w, 0), ["Your eyes momentarily itch."]);
    w.hero_props.get_mut(Prop::Blinded).extrinsic = 0;
    w.hero.afflictions.transient.hallucinating = 10;
    assert_eq!(
        said(&mut w, 50),
        ["Oh, bummer!  Everything is dark!  Help!"]
    );
    assert_eq!(
        said(&mut w, 0),
        ["Far out!  Everything is all cosmic again!"]
    );
}
