//! M5b G2: the other touches against C (uhitm.c `mhitm_ad_tlpt`, `_curs`,
//! `_drin`, `_poly`, `_heal`, `_halu`, `_legs`, `_famn`, `_pest`, `_dise`;
//! eat.c `eat_brains`, sit.c `attrcurse`, spell.c `losespells`, weapon.c
//! `drain_weapon_skill`, mhitm.c `mon_poly`, mhitu.c `diseasemu`).

use nethacked_arena::{ActorId, ItemLocation};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_sim::oracle::{hero_diff, load_mhitm_table, replay_mhitm, MhitmRow};
use nethacked_sim::progress::{A_CON, A_DEX, A_INT};
use nethacked_sim::{Buc, SimulationWorld, SpellKind};
use nethacked_types::{AttackType, DamageType, Skill, SkillLevel};

use crate::theft_tests::{attacker, heroine, wait};

/// The row staged where C left the hero after the row before: the loader
/// stages a row's `changed` lines for its own comparison only.
fn staged_as_c_left_it(rows: &[MhitmRow], i: usize) -> bool {
    let Some(prev) = i.checked_sub(1).map(|p| &rows[p]) else {
        return true;
    };
    let hero = prev.changed.iter().filter(|l| l.tag == "hero");
    hero.into_iter()
        .all(|l| hero_diff(rows[i].world(), &l.fields).is_empty())
}

/// C's hero has Con 16 and Dex 9, as her draws show (`diseasemu`'s
/// `rn1(ACURR(A_CON), 20)`, `mhitm_ad_legs`'s `rnd(60 - ACURR(A_DEX))`); the
/// rows record only her `str`.
fn as_c_hero(w: &mut SimulationWorld) {
    for (a, v) in [(A_CON, 16), (A_DEX, 9)] {
        w.progress.attr_base[a] += v - w.hero_attr(a);
    }
}

/// C's hero sees nothing from case 137 to the `stck` rows: case 136's
/// `make_blinded` ran `vision_recalc` (potion.c:342-348) and the kit's
/// cleanup put back `u` (`u = save_u`) without one, so her view stayed dark;
/// the rows do not record what she sees.
fn in_the_dark(row: &MhitmRow) -> bool {
    (137..=184).contains(&row.case)
}

/// The row whose call goes on into `polyself` (polyself.c, M7): `mon_poly`
/// on the hero (mhitm.c:1132) is ported up to its metamorphosis line.
fn polyself(row: &MhitmRow) -> bool {
    row.handler == "poly" && row.branch == "mvh" && !row.mc && !row.resist
}

/// The row up to the first draw of `polyself` (polyself.c:490) and no further
/// (GR10-4): C's draws, lines and state after it are `polyself`'s own. What
/// stays is the negation draw (uhitm.c:87), the "hits!" line and the
/// metamorphosis line (mhitm.c:1135), each compared as for any row.
fn up_to_polyself(row: &MhitmRow) -> MhitmRow {
    let mut row = row.clone();
    let stop = row
        .draws
        .iter()
        .position(|d| d.site.starts_with("polyself polyself.c:490 "));
    row.draws.truncate(stop.expect("polyself draws"));
    let last = row
        .msgs
        .iter()
        .position(|m| m.starts_with("You are subjected"));
    row.msgs.truncate(last.expect("the metamorphosis line") + 1);
    (row.changed, row.cleaned) = (Vec::new(), Vec::new());
    row
}

fn touch_type(handler: &str) -> Option<DamageType> {
    Some(match handler {
        "tlpt" => DamageType::Teleport,
        "curs" => DamageType::Curse,
        "drin" => DamageType::DrainInt,
        "poly" => DamageType::Polymorph,
        "heal" => DamageType::Heal,
        "halu" => DamageType::Hallucinate,
        "legs" => DamageType::Legs,
        "famn" => DamageType::Famine,
        "pest" => DamageType::Pestilence,
        "dise" => DamageType::Disease,
        _ => return None,
    })
}

/// Each row of the ten handlers agrees with C up to the first stub of
/// another lane it reaches (`make_sick`, `resist`, `mhitm_ad_phys`...).
#[test]
fn the_mhitm_rows_of_the_ten_touches_agree_with_c() {
    let rows = load_mhitm_table();
    let mut replayed = std::collections::BTreeSet::new();
    let mut failed = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let Some(ad) = touch_type(&row.handler) else {
            continue;
        };
        let what = format!(
            "{} {} mc={} resist={}",
            row.handler, row.branch, row.mc, row.resist
        );
        if !staged_as_c_left_it(&rows, i) {
            println!("{what}: staged before the last call's change, not compared");
            continue;
        }
        // the rows' draws carry C's draw number before the function
        let mut row = row.clone();
        if polyself(&row) {
            row = up_to_polyself(&row);
        }
        for d in &mut row.draws {
            d.func = d.func.rsplit(' ').next().unwrap_or_default().to_string();
        }
        let unseen = in_the_dark(&row);
        let report = replay_mhitm(&row, |w, r| {
            let (magr, mdef) = (r.magr_in(w), r.mdef_in(w));
            as_c_hero(w);
            // the monster of the row is unseen as C's hero does not see it
            let mon = if magr == w.player_id { mdef } else { magr };
            let minvis = w.arena.actors[mon].mon.minvis;
            w.arena.actors[mon].mon.minvis = minvis || unseen;
            let mut mhm = r.mhm_before();
            let mut events = Vec::new();
            w.mhitm_adtyping(magr, &r.attack(ad), mdef, &mut mhm, &mut events);
            w.arena.actors[mon].mon.minvis = minvis;
            (mhm, events)
        });
        if !report.differed.is_empty() {
            failed.push(format!("{what}: {}", report.summary()));
        }
        replayed.insert(format!("{} {}", row.handler, row.branch));
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    // each handler's three branches: uhitm, mhitu and mhitm
    assert_eq!(replayed.len(), 30, "{replayed:?}");
}

fn said_has(said: &[String], line: &str) -> bool {
    said.iter().any(|l| l == line)
}

/// The monster moves again this turn, and the hero lives through it.
fn again(w: &mut SimulationWorld, mon: ActorId) -> Vec<String> {
    let pid = w.player_id;
    (w.arena.actors[pid].hp, w.arena.actors[pid].max_hp) = (500, 500);
    w.arena.actors[mon].movement = 12;
    wait(w)
}

/// C uhitm.c mhitm_ad_drin on the hero: the tentacles (mhitu.c hitmsg),
/// "Your brain is eaten!" (eat.c eat_brains), Int down `rnd(2)`, then
/// `losespells` and `drain_weapon_skill` each on `!rn2(5)`. With one spell
/// known, `losespells` forgets it when `rn2(2)` gives 1: once in ten hits;
/// the one trained skill is drained once in five.
#[test]
fn a_mind_flayer_eats_the_brain_and_may_drain_spells_and_skills() {
    let mut w = heroine();
    let flayer = attacker(
        &mut w,
        M::MIND_FLAYER,
        AttackType::Tentacle,
        DamageType::DrainInt,
    );
    let (mut forgot, mut drained) = (0, 0);
    let n = 400;
    for _ in 0..n {
        w.progress.attr_base[A_INT] = 18;
        w.known_spells = vec![(SpellKind::ForceBolt, 20000)];
        w.hero
            .skills
            .skills
            .insert(Skill::Dagger, SkillLevel::Basic);
        w.hero.skills.record = vec![Skill::Dagger];
        let said = again(&mut w, flayer);
        assert!(
            said_has(&said, "The mind flayer's tentacles suck your brain!"),
            "{said:?}"
        );
        assert!(said_has(&said, "Your brain is eaten!"), "{said:?}");
        let lost = 18 - w.progress.attr_base[A_INT];
        assert!((1..=2).contains(&lost), "{lost}");
        forgot += usize::from(w.known_spells[0].1 == 0);
        if w.hero.skills.level(Skill::Dagger) == SkillLevel::Unskilled {
            drained += 1;
            assert!(
                said_has(&said, "You forget your training in dagger."),
                "{said:?}"
            );
        }
    }
    let near = |count: usize, p: f64| ((count as f64 / n as f64) - p).abs() < 0.05;
    assert!(near(forgot, 0.1), "{forgot}");
    assert!(near(drained, 0.2), "{drained}");
}

/// C uhitm.c mhitm_ad_curs on the hero: a gremlin curses only at night
/// (`!night() && mdat == &mons[PM_GREMLIN]` returns). The engine has no
/// clock and it is always day (`night()` is false: M7), so the gremlin's
/// hits take nothing. Any other curser does what the gremlin does by night:
/// on `!rn2(10)` it chuckles and `attrcurse` (sit.c) takes the first held
/// intrinsic from case `rnd(11)` on; aggravation, case 11, is reached from
/// every case.
#[test]
fn a_gremlin_takes_an_intrinsic_at_night() {
    let aggravating = |w: &mut SimulationWorld| {
        w.hero_props.get_mut(Prop::AggravateMonster).intrinsic |= FROMOUTSIDE;
    };
    let mut w = heroine();
    aggravating(&mut w);
    let gremlin = attacker(&mut w, M::GREMLIN, AttackType::Claw, DamageType::Curse);
    for _ in 0..100 {
        let said = again(&mut w, gremlin);
        assert!(!said_has(&said, "You feel less attractive."), "{said:?}");
    }
    assert_ne!(
        w.hero_props.get(Prop::AggravateMonster).intrinsic & FROMOUTSIDE,
        0
    );

    let mut w = heroine();
    aggravating(&mut w);
    let curser = attacker(&mut w, M::GNOME, AttackType::Claw, DamageType::Curse);
    let mut hits = 0;
    let said = loop {
        hits += 1;
        let said = again(&mut w, curser);
        if said_has(&said, "You feel less attractive.") || hits == 200 {
            break said;
        }
    };
    let curse = [
        "The gnome hits!",
        "The gnome chuckles.",
        "You feel less attractive.",
    ];
    assert!(said.windows(3).any(|w| w == curse), "{said:?}");
    assert_eq!(
        w.hero_props.get(Prop::AggravateMonster).intrinsic & FROMOUTSIDE,
        0
    );
}

/// C uhitm.c mhitm_ad_heal: a nurse's hit on a hero with no weapon and no
/// armor heals her `rnd(7)` up to her maximum, which may rise by one.
#[test]
fn a_nurse_heals_a_bare_hero() {
    let mut w = heroine();
    let pid = w.player_id;
    (w.arena.actors[pid].hp, w.arena.actors[pid].max_hp) = (1, 30);
    attacker(&mut w, M::NURSE, AttackType::Claw, DamageType::Heal);
    let said = wait(&mut w);
    assert!(
        said_has(&said, "The nurse hits!  (I hope you don't mind.)"),
        "{said:?}"
    );
    let hp = w.arena.actors[pid].hp;
    assert!((2..=8).contains(&hp), "{hp}");
}

/// C uhitm.c:4458-4471: in low boots a leg attack pricks the exposed part
/// of the leg on `rn2(2)`, else pricks through the boot on `!rn2(5)`, else
/// only scratches it: a half, a tenth, two fifths. Other boots take no
/// exposed part: a fifth, four fifths.
#[test]
fn boots_turn_a_leg_attack_as_often_as_c() {
    let ways = [
        "pricks the exposed part of your",
        "pricks through your",
        "scratches your",
    ];
    for (boots, p) in [
        (K::LOW_BOOTS, [0.5, 0.1, 0.4]),
        (K::HIGH_BOOTS, [0.0, 0.2, 0.8]),
    ] {
        let mut w = heroine();
        let at = ItemLocation::CarriedBy(w.player_id);
        let rec = w
            .ruleset
            .create_item_record_by_id(boots, at, Buc::Uncursed)
            .unwrap();
        let id = w.arena.spawn_item(rec);
        w.setworn(Some(id), WornMask::W_ARMF);
        let xan = attacker(&mut w, M::XAN, AttackType::Sting, DamageType::Legs);
        let n = 600;
        let mut count = [0usize; 3];
        for _ in 0..n {
            let said = again(&mut w, xan);
            let way = ways
                .iter()
                .position(|way| said.iter().any(|l| l.contains(way)));
            count[way.unwrap_or_else(|| panic!("{said:?}"))] += 1;
        }
        for (c, p) in count.iter().zip(p) {
            assert!(
                ((*c as f64 / n as f64) - p).abs() < 0.06,
                "{boots:?}: {count:?}"
            );
        }
    }
}

/// C uhitm.c:2884-2900 mhitm_ad_tlpt on the hero (finding O5: the oracle
/// cannot record `hit-tlpt`): the hit, "Your position suddenly seems very
/// uncertain!" (no teleport control) and `tele()`: she is elsewhere.
#[test]
fn a_teleporting_hit_moves_the_hero() {
    let mut w = heroine();
    let pid = w.player_id;
    let before = w.arena.actors[pid].coord;
    attacker(
        &mut w,
        M::QUANTUM_MECHANIC,
        AttackType::Claw,
        DamageType::Teleport,
    );
    let said = wait(&mut w);
    let uncertain = "Your position suddenly seems very uncertain!";
    assert_eq!(
        said[..2],
        ["The quantum mechanic hits!", uncertain],
        "{said:?}"
    );
    assert_ne!(w.arena.actors[pid].coord, before);
}
