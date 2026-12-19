//! M5b C1: a monster's spells (C mcastu.c `castmu`, `buzzmu` and the
//! `mcast_*` spells; sit.c `rndcurse`), against the `cast-*` traces and C's
//! lines.

#[path = "support/c_attack.rs"]
mod c_attack;
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use c_attack::call_attack;
use nethacked_arena::{ActorId, ItemId, MSpeed};
use nethacked_data::{ItemKindId, MonsterSpeciesId};
use nethacked_sim::mon_types::MAttk;
use nethacked_sim::oracle::{self, replay_calls, CallDiff, CallOutcome, CallRet, Draw};
use nethacked_sim::SimulationWorld;
use nethacked_types::{Attack, AttackType, Coord, Locale};

use crate::elements_tests::{draw, lines};

const CAST_TRACES: [&str; 5] = [
    "cast-shaman",
    "cast-orc",
    "cast-priest",
    "cast-lich",
    "cast-lich-far",
];

/// The two calls that differ for want of other lanes' parts: the name of an
/// aligned priest (C `priestname`, "the priest of Odin", not modelled, M5c),
/// and `obfree`'s `find_ac` (mgear/meal.rs, world.rs
/// `remove_destroyed_item_equipment`), which C leaves to allmain.c:453 after
/// destroy_arm has destroyed a worn shield.
fn known(name: &str, d: &CallDiff) -> bool {
    let text = |k: &str| d.diffs.iter().all(|x| x.text.contains(k));
    (name == "cast-priest" && text("priest of Odin")) || (name == "cast-lich" && text("hero ac"))
}

#[test]
fn every_castmu_of_the_cast_traces_agrees_with_c() {
    let mut agreed = 0;
    for name in CAST_TRACES {
        let t = oracle::load(name);
        let r = replay_calls(&t, "castmu", |w, a| {
            let mut events = Vec::new();
            let mon = a.mon.expect("the caster");
            let thinks = a.flag("thinks_it_foundyou");
            let hit = w.castmu(
                mon,
                &call_attack(a),
                thinks,
                a.flag("foundyou"),
                &mut events,
            );
            CallOutcome::new(CallRet::Int(i64::from(hit.0)), events)
        });
        agreed += r.agreed;
        let odd: Vec<_> = r.differed.iter().filter(|d| !known(name, d)).collect();
        assert!(odd.is_empty(), "{name}: {}", r.summary());
        let entered: Vec<_> = r
            .entered
            .keys()
            .filter(|k| !["nasty", "clonewiz"].contains(&k.as_str()))
            .collect();
        assert!(entered.is_empty(), "{name}: {entered:?}");
    }
    assert!(agreed >= 83, "{agreed}");
}

/// A level-`level` caster of `species` east of the hero, awake and ready
/// (`mspec_used` 0); the hero has 200 hit points.
pub(crate) fn caster(species: MonsterSpeciesId, level: u32) -> (SimulationWorld, ActorId) {
    let mut w = walk::room();
    w.set_locale(Locale::En);
    let pid = w.player_id;
    (w.arena.actors[pid].hp, w.arena.actors[pid].max_hp) = (200, 200);
    let mon = walk::spawn(&mut w, species, walk::at(21, 10));
    let m = &mut w.arena.actors[mon];
    (m.level, m.mspec_used, m.mon.msleeping) = (level, 0, false);
    w.vision_recalc();
    (w, mon)
}

/// The caster's `AT_MAGC` attack.
pub(crate) fn magc(w: &SimulationWorld, mon: ActorId) -> Attack {
    let def = w
        .ruleset
        .monster_for_actor(&w.arena.actors[mon])
        .expect("a species");
    *def.attacks
        .iter()
        .find(|a| a.at == AttackType::Magic)
        .expect("AT_MAGC")
}

/// `castmu(mon, AT_MAGC, thinks, found)` on C's draws `tape`, all of them.
pub(crate) fn cast(
    w: &mut SimulationWorld,
    mon: ActorId,
    (thinks, found): (bool, bool),
    tape: Vec<Draw>,
) -> (MAttk, Vec<String>) {
    w.attach_tape(tape);
    let a = magc(w, mon);
    let mut events = Vec::new();
    let hit = w.castmu(mon, &a, thinks, found, &mut events);
    assert_eq!(w.tape_left(), 0, "C's draws left over");
    (hit, lines(&events))
}

/// C choose_monster_spell (mcastu.c:419): a level above the list's top (20
/// for a wizard) is drawn again `rn2(20)` unless `rn2(20)` is 0; the spell
/// is the highest of that level or below. With `mspec_used` set, cursetxt
/// says whether it was undirected (cure self) or at her (touch of death).
#[test]
fn a_hostile_caster_picks_what_c_picks() {
    for (second, said) in [
        (5, "points all around, then curses."),
        (0, "points at you, then curses."),
    ] {
        let (mut w, mon) = caster(MonsterSpeciesId::MASTER_LICH, 25);
        let m = &mut w.arena.actors[mon];
        (m.mspec_used, m.hp) = (1, 1);
        let tape = vec![
            draw("rn2", &[25], 22),
            draw("rn2", &[20], second),
            draw("rn2", &[20], 1),
        ];
        let tape = if second == 0 {
            tape[..2].to_vec()
        } else {
            tape
        };
        let (hit, said_) = cast(&mut w, mon, (true, true), tape);
        assert_eq!(
            (hit, said_),
            (MAttk::MISS, vec![format!("The master lich {said}")])
        );
    }
}

/// GR9-1, C castmu (mcastu.c:158-164): an undirected call draws
/// choose_monster_spell and gives up, uncharged, on a spell at her; an
/// undirected one is cast and charges `mspec_used`.
#[test]
fn an_undirected_call_draws_choose_monster_spell_and_casts_only_undirected() {
    let (mut w, mon) = caster(MonsterSpeciesId::DEMILICH, 14);
    let (hit, said) = cast(&mut w, mon, (false, false), vec![draw("rn2", &[14], 0)]);
    assert_eq!(
        (hit, said.len(), w.arena.actors[mon].mspec_used),
        (MAttk::MISS, 0, 0)
    );
    let tape = vec![draw("rn2", &[14], 2), draw("rn2", &[140], 50)];
    let (hit, said) = cast(&mut w, mon, (false, false), tape);
    assert_eq!(hit, MAttk::HIT);
    assert_eq!(said[0], "The demilich casts a spell!");
    assert_eq!(w.arena.actors[mon].mon.permspeed, MSpeed::Fast, "{said:?}");
    assert_eq!(w.arena.actors[mon].mspec_used, 2);
}

/// C spell_would_be_useless (mcastu.c:917): a peaceful caster skips the
/// hostile spells (and disappearing unseen) down to haste self.
#[test]
fn a_peaceful_caster_never_casts_a_hostile_spell() {
    let (mut w, mon) = caster(MonsterSpeciesId::DEMILICH, 14);
    w.arena.actors[mon].is_peaceful = true;
    let tape = vec![draw("rn2", &[14], 13), draw("rn2", &[140], 50)];
    let (hit, said) = cast(&mut w, mon, (false, false), tape);
    assert_eq!(
        (hit, said[0].as_str()),
        (MAttk::HIT, "The demilich casts a spell!")
    );
    assert_eq!(w.arena.actors[mon].mon.permspeed, MSpeed::Fast);
}

/// C castmu (mcastu.c:183-186): a cast, even a fumbled one, rests the
/// caster `10 - m_lev` turns below level 8 and 2 from there.
#[test]
fn a_cast_sets_mspec_used_by_level() {
    for (level, rest) in [(5, 5), (7, 3), (8, 2), (10, 2)] {
        let (mut w, mon) = caster(MonsterSpeciesId::KOBOLD_SHAMAN, level);
        let tape = vec![
            draw("rn2", &[i64::from(level)], 0),
            draw("rn2", &[i64::from(level) * 10], 0),
        ];
        let (hit, _) = cast(&mut w, mon, (true, true), tape);
        assert_eq!(
            (hit, w.arena.actors[mon].mspec_used),
            (MAttk::MISS, rest),
            "level {level}"
        );
    }
}

/// GR9-2, C dochug (monmove.c:900-907): an undirected cast that hits
/// bypasses m_move; a caster whose cast fails walks on. A demilich, as it is
/// not covetous: tactics would move a master lich first (monmove.c:782-787).
#[test]
fn a_hit_of_an_undirected_cast_keeps_the_caster_in_place() {
    let (mut w, lich) = caster(MonsterSpeciesId::DEMILICH, 17);
    let (pid, start) = (w.player_id, walk::at(24, 10));
    let (mut cast_, mut walked) = (0, 0);
    for _ in 0..80 {
        w.arena.actors.retain(|id, _| id == pid || id == lich);
        let m = &mut w.arena.actors[lich];
        (m.coord, m.mspec_used, m.hp, m.mon.mux, m.mon.muy) = (start, 0, 1, 20, 10);
        let mut events = Vec::new();
        w.dochugw(lich, true, &mut events);
        let now = w.arena.actors[lich].coord;
        if lines(&events)
            .iter()
            .any(|l| l == "The demilich casts a spell!")
        {
            cast_ += 1;
            assert_eq!(now, start, "{:?}", lines(&events));
        } else if now != start {
            walked += 1;
        }
    }
    assert!(cast_ > 0 && walked > 0, "{cast_} casts, {walked} walks");
}

/// C castmu (mcastu.c:199-205): a spell at her that misses where she is,
/// after `mspec_used` is charged.
#[test]
fn a_cast_at_a_displaced_image_says_thin_air() {
    let (mut w, mon) = caster(MonsterSpeciesId::KOBOLD_SHAMAN, 10);
    let (hit, said) = cast(&mut w, mon, (true, false), vec![draw("rn2", &[10], 0)]);
    assert_eq!(said, ["The kobold shaman casts a spell at thin air!"]);
    assert_eq!((hit, w.arena.actors[mon].mspec_used), (MAttk::MISS, 2));
}

/// C castmu (mcastu.c:209-214): `rn2(ml * 10) < 20` fumbles.
#[test]
fn the_air_crackles_when_the_cast_is_fumbled() {
    let (mut w, mon) = caster(MonsterSpeciesId::KOBOLD_SHAMAN, 10);
    let tape = vec![draw("rn2", &[10], 0), draw("rn2", &[100], 19)];
    let (hit, said) = cast(&mut w, mon, (true, true), tape);
    assert_eq!(
        (hit, said),
        (
            MAttk::MISS,
            vec!["The air crackles around the kobold shaman.".into()]
        )
    );
    w.arena.actors[mon].mspec_used = 0;
    let tape = vec![
        draw("rn2", &[10], 0),
        draw("rn2", &[100], 20),
        draw("d", &[6, 6], 3),
    ];
    let (hit, said) = cast(&mut w, mon, (true, true), tape);
    assert_eq!(hit, MAttk::HIT);
    assert_eq!(
        said,
        [
            "The kobold shaman casts a spell at you!",
            "You get a slight headache."
        ]
    );
}

/// C castmu (mcastu.c:209): a confused caster fumbles below 100.
#[test]
fn a_confused_caster_fumbles_more() {
    for mconf in [false, true] {
        let (mut w, mon) = caster(MonsterSpeciesId::KOBOLD_SHAMAN, 10);
        w.arena.actors[mon].mon.mconf = mconf;
        let mut tape = vec![draw("rn2", &[10], 0), draw("rn2", &[100], 50)];
        if !mconf {
            tape.push(draw("d", &[6, 6], 3));
        }
        let (hit, _) = cast(&mut w, mon, (true, true), tape);
        assert_eq!(hit, if mconf { MAttk::MISS } else { MAttk::HIT });
    }
}

/// `buzzmu` of `mon` 30 times from four squares east: each hit says `line`
/// first and leaves no buzzer; the number of hits.
fn zaps(w: &mut SimulationWorld, mon: ActorId, line: &str) -> usize {
    w.arena.actors[mon].coord = walk::at(24, 10);
    w.vision_recalc();
    let a = magc(w, mon);
    let hits = (0..30).filter(|_| {
        let mut events = Vec::new();
        let hit = w.buzzmu(mon, &a, &mut events);
        let said = lines(&events);
        assert_eq!(
            hit == MAttk::HIT,
            said.first().is_some_and(|l| l == line),
            "{said:?}"
        );
        assert_eq!(w.attack.buzzer, None);
        hit == MAttk::HIT
    });
    hits.count()
}

/// C buzzmu (mcastu.c:989-1012): a lich's spell (AD_SPEL) is no ray and
/// does nothing at range, drawing nothing; a caster of cold (AD_COLD),
/// lined up and `rn2(3)`, zaps a bolt through buzz.
#[test]
fn a_lich_zaps_a_ray_spell_through_buzz() {
    let (mut w, lich) = caster(MonsterSpeciesId::LICH, 11);
    w.arena.actors[lich].coord = walk::at(24, 10);
    w.attach_tape(Vec::new());
    let mut events = Vec::new();
    let hit = w.buzzmu(lich, &magc(&w, lich), &mut events);
    assert_eq!((hit, events.len()), (MAttk::MISS, 0));
    let (mut w, prince) = caster(MonsterSpeciesId::ASMODEUS, 49);
    assert!(zaps(&mut w, prince, "Asmodeus zaps you with a bolt of cold!") > 0);
}

/// C buzzmu (mcastu.c:1003-1017): an Angel's magic missile (AD_MAGM).
#[test]
fn an_angel_zaps_its_magic_missile_through_buzz() {
    let (mut w, angel) = caster(MonsterSpeciesId::ANGEL, 14);
    assert!(zaps(&mut w, angel, "The Angel zaps you with a magic missile!") > 0);
}

/// A stack of `quan` `kind` on the floor at `c`.
pub(crate) fn drop_stack(w: &mut SimulationWorld, c: Coord, kind: ItemKindId, quan: u32) -> ItemId {
    let id = walk::drop_at(w, c, kind);
    w.arena.items[id].quantity = quan;
    id
}

/// A hostile `species` at `c` that knows where the hero is.
pub(crate) fn spawn(w: &mut SimulationWorld, species: MonsterSpeciesId, c: Coord) -> ActorId {
    walk::spawn(w, species, c)
}
