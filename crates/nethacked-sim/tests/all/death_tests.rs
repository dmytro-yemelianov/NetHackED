//! D1: a monster's death (C mon.c `mondead`, `xkilled`, `monkilled`,
//! `m_detach`; steal.c `relobj`). The deaths of the traces come first; below
//! them the lines of C that no trace reaches, each with its place in C.

#[path = "support/death.rs"]
mod death;
#[path = "support/gear.rs"]
mod gear;
#[path = "support/pack_hero.rs"]
mod pack_hero;

use death::{agrees, deaths, Death};
use gear::{give_worn, monster, said};
use nethacked_arena::{ActorId, ActorSpecies, ItemLocation};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as Pm, WornMask};
use nethacked_sim::mdeath::{KilledHow, XKILL_GIVEMSG};
use nethacked_sim::oracle::{sq_diff, sq_fields};
use nethacked_sim::{Buc, Coord, SimulationWorld};
use nethacked_types::DamageType;
use pack_hero::hero;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// A line of the hero's kill.
fn is_kill(m: &str) -> bool {
    m.starts_with("You kill ") || m.starts_with("You destroy ")
}

/// The hero's kills of `trace` whose victim stood where she struck: the
/// first line of its command (the next ones are an explosion's, M5b).
fn kills(trace: &str) -> Vec<(Death, ActorId, Coord)> {
    let first = deaths(trace, is_kill).into_iter().filter(|d| d.nth == 0);
    first
        .filter_map(|d| {
            let at = d.target?;
            let mon = d.world.actor_at(at)?;
            Some((d, mon, at))
        })
        .collect()
}

/// The C species index of a monster in the world.
fn species(w: &SimulationWorld, mon: ActorId) -> Pm {
    let def = w.ruleset.monster_for_actor(&w.arena.actors[mon]);
    def.and_then(|d| d.id).expect("a species of C")
}

// C: mon.c:3477-3740 xkilled, mon.c:3081-3177 mondead, mon.c:2734-2803 m_detach
#[test]
fn every_xkilled_of_the_death_traces_agrees() {
    let traces = [
        "death-belongings",
        "death-corpses",
        "death-lifesaving",
        "death-undead",
    ];
    let mut replayed = 0;
    for trace in traces {
        for (d, mon, at) in kills(trace) {
            let pm = species(&d.world, mon);
            let r = agrees(&d, |w, ev| w.xkilled(mon, XKILL_GIVEMSG, ev));
            let place = format!("{trace} turn {} {pm:?}", d.turn);
            if let Some(sq) = d.square(at).filter(|_| d.deaths_in_command == 1) {
                // the pile C left; the square's other fields are the world's
                let mut model = sq_fields(&r.world, at);
                if let Some(pile) = sq.fields.get("pile") {
                    model.insert("pile".into(), pile.clone());
                }
                let mut diff = sq_diff(&r.world, at, &model);
                // what the hero saw up close later in the command (a knockback)
                diff.retain(|f| !f.ends_with("].dknown"));
                assert_eq!(diff, Vec::<String>::new(), "{place}");
            }
            let vitals = d
                .after
                .iter()
                .find(|l| l.tag == "vitals" && l.word_int(0) == Ok(i64::from(pm.0)));
            if let Some(v) = vitals.filter(|_| r.world.arena.actors[mon].hp == 0) {
                let died = r.world.ending.died.get(&pm).copied().unwrap_or(0);
                assert_eq!(i64::from(died), v.int("died"), "{place}");
            }
            replayed += 1;
        }
    }
    // the kills of the four traces, the sixteen of death-undead among them
    assert_eq!(replayed, 25, "kills replayed");
}

// C: mon.c:3377-3418 monkilled, mon.c:3253-3263 mondied
#[test]
fn every_kill_of_a_pet_in_the_death_traces_agrees() {
    let mut replayed = 0;
    for trace in ["death-growup", "death-wraith"] {
        for d in deaths(trace, |m| m == "The newt is killed!") {
            let gone = d.gone();
            let [m_id] = gone.as_slice() else {
                continue; // which newt it was is not known
            };
            let Some(mon) = nethacked_sim::oracle::mon_by_id(&d.world, *m_id) else {
                continue;
            };
            let how = KilledHow::Attack(DamageType::Phys);
            agrees(&d, |w, ev| w.monkilled(mon, Some(""), how, ev));
            replayed += 1;
        }
    }
    assert!(replayed >= 10, "{replayed} kills replayed");
}

/// A Valkyrie next to a jackal on (11, 5).
fn hero_and(name: &str) -> (SimulationWorld, ActorId) {
    let mut w = hero();
    let mon = monster(&mut w, name, 11);
    (w, mon)
}

/// The objects on a square, newest first.
fn floor(w: &SimulationWorld, at: Coord) -> Vec<Option<K>> {
    let pile = w.arena.items_at_floor(at);
    pile.into_iter().map(|id| w.otyp(id)).collect()
}

// C: mon.c:2770-2780 (m_detach: relobj after mon_leaving_level), mon.c:3615
// (make_corpse after mondead)
#[test]
fn the_pack_falls_before_the_corpse() {
    let (mut w, orc) = hero_and("hill orc");
    let at = w.arena.actors[orc].coord;
    give_worn(
        &mut w,
        orc,
        K::ORCISH_HELM,
        Buc::Uncursed,
        0,
        WornMask::W_ARMH,
    );
    give_worn(
        &mut w,
        orc,
        K::ORCISH_DAGGER,
        Buc::Uncursed,
        0,
        WornMask::W_WEP,
    );
    // the gift's rn2(6) and corpse_chance: a hill orc is not big
    w.attach_open_tape(w_tape(&[("rn2", 6, 1), ("rn2", 2, 0)]));
    said(&mut w, |w, ev| w.xkilled(orc, XKILL_GIVEMSG, ev));
    let pile = floor(&w, at);
    assert_eq!(pile.first(), Some(&Some(K::CORPSE)), "{pile:?}");
    assert!(pile.contains(&Some(K::ORCISH_HELM)), "{pile:?}");
    assert!(pile.contains(&Some(K::ORCISH_DAGGER)), "{pile:?}");
    assert!(w.minvent(orc).is_empty());
    let helm = w
        .arena
        .items_at_floor(at)
        .into_iter()
        .find(|i| w.otyp(*i) == Some(K::ORCISH_HELM));
    assert_eq!(w.arena.items[helm.unwrap()].obj.owornmask, 0);
}

// C: steal.c:892-893 (relobj: a pet lets go of its droppables only,
// dogmove.c droppables), steal.c:836 ("%s drops %s.", flags.verbose)
#[test]
fn a_pet_lets_go_of_all_but_what_it_wears_and_wields() {
    let (mut w, orc) = hero_and("hill orc");
    let at = w.arena.actors[orc].coord;
    let helm = K::ORCISH_HELM;
    give_worn(&mut w, orc, helm, Buc::Uncursed, 0, WornMask::W_ARMH);
    let dagger = K::ORCISH_DAGGER;
    give_worn(&mut w, orc, dagger, Buc::Uncursed, 0, WornMask::W_WEP);
    gear::give(&mut w, orc, K::APPLE, Buc::Uncursed, 0);
    gear::give(&mut w, orc, K::FORTUNE_COOKIE, Buc::Uncursed, 0);
    let lines = said(&mut w, |w, ev| w.relobj(orc, 0, true, ev));
    let mut pile = floor(&w, at);
    pile.sort();
    let mut want = vec![Some(K::APPLE), Some(K::FORTUNE_COOKIE)];
    want.sort();
    assert_eq!(pile, want);
    let kept: Vec<_> = (w.minvent(orc).into_iter()).map(|i| w.otyp(i)).collect();
    assert_eq!(kept.len(), 2, "{kept:?}");
    assert!(kept.contains(&Some(helm)) && kept.contains(&Some(dagger)));
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines.contains(&"The hill orc drops an apple.".to_string()));
}

/// Draws of the shape of [`gear::tape`].
fn w_tape(draws: &[(&str, i64, i64)]) -> Vec<nethacked_sim::oracle::Draw> {
    let draw = |(func, arg, result): &(&str, i64, i64)| nethacked_sim::oracle::Draw {
        func: (*func).into(),
        args: vec![*arg],
        result: *result,
        site: String::new(),
    };
    draws.iter().map(draw).collect()
}

// C: mon.c:3172-3175 (mondead: it stays on fmon), mon.c:2487 dmonsfree
#[test]
fn a_dead_monster_stays_in_the_walk_until_the_round_ends() {
    let (mut w, jackal) = hero_and("jackal");
    said(&mut w, |w, ev| w.xkilled(jackal, XKILL_GIVEMSG, ev));
    assert!(w.fmon().contains(&jackal), "it stays in fmon");
    let m = &w.arena.actors[jackal];
    assert_eq!((m.hp, m.is_dead), (0, true), "with no points, off the map");
    assert_eq!(w.actor_at(m.coord), None);
    assert_ne!(m.mon.mstate & nethacked_arena::MON_DETACH, 0);
    w.dmonsfree();
    assert!(!w.fmon().contains(&jackal));
    assert!(w.arena.actors.get(jackal).is_none());
}

// C: mon.c:3114-3117 (mondead: set_mon_data(mtmp, &mons[mtmp->cham]) before
// the count of the dead)
#[test]
fn a_killed_chameleon_counts_as_a_chameleon() {
    let (mut w, cham) = hero_and("jackal");
    w.arena.actors[cham].mon.cham = Some(ActorSpecies::Vanilla(Pm::CHAMELEON.c_name().into()));
    said(&mut w, |w, ev| w.xkilled(cham, XKILL_GIVEMSG, ev));
    assert_eq!(species(&w, cham), Pm::CHAMELEON);
    assert_eq!(w.arena.actors[cham].mon.cham, None);
    assert_eq!(w.ending.died.get(&Pm::CHAMELEON), Some(&1));
    assert_eq!(w.ending.died.get(&Pm::JACKAL), None);
}

// C: mon.c:629-648 (make_corpse of a zombie: its living kind, TAINT_AGE + 1
// older), mon.c:417 undead_to_corpse
#[test]
fn a_zombie_leaves_an_old_corpse_of_its_kind() {
    let (mut w, zombie) = hero_and("human zombie");
    let at = w.arena.actors[zombie].coord;
    let moves = w.scheduler.turn as i64;
    w.attach_open_tape(w_tape(&[("rn2", 6, 1), ("rn2", 3, 0)]));
    let lines = said(&mut w, |w, ev| w.xkilled(zombie, XKILL_GIVEMSG, ev));
    assert_eq!(
        lines.first().map(String::as_str),
        Some("You destroy the human zombie!")
    );
    let corpse = w.arena.items_at_floor(at)[0];
    assert_eq!(w.otyp(corpse), Some(K::CORPSE));
    let human = nethacked_arena::CorpseSpecies::Vanilla(Pm::HUMAN.c_name().into());
    assert_eq!(w.arena.items[corpse].corpse_species, Some(human));
    assert_eq!(w.arena.items[corpse].obj.age, moves - 51);
}

// C: mon.c:2839-2884 lifesaved_monster
#[test]
fn an_amulet_saves_a_monster_once() {
    let (mut w, orc) = hero_and("hill orc");
    let amulet = give_worn(
        &mut w,
        orc,
        K::AMULET_OF_LIFE_SAVING,
        Buc::Uncursed,
        0,
        WornMask::W_AMUL,
    );
    let lines = said(&mut w, |w, ev| w.xkilled(orc, XKILL_GIVEMSG, ev));
    assert_eq!(
        lines,
        [
            "You kill the hill orc!",
            "But wait...",
            "The hill orc's medallion begins to glow!",
            "The hill orc looks much better!",
            "The medallion crumbles to dust!",
        ]
    );
    let m = &w.arena.actors[orc];
    assert!(
        m.hp >= 10 && m.hp == m.max_hp && !m.is_dead,
        "{} of {}",
        m.hp,
        m.max_hp
    );
    assert!(w.arena.items.get(amulet).is_none(), "the amulet is gone");
    assert!(w.oc_name_known(K::AMULET_OF_LIFE_SAVING), "and known");
    assert_eq!(w.actor_at(m.coord), Some(orc));
    let lines = said(&mut w, |w, ev| w.xkilled(orc, XKILL_GIVEMSG, ev));
    assert_eq!(
        lines.first().map(String::as_str),
        Some("You kill the hill orc!")
    );
    assert_eq!(w.arena.actors[orc].hp, 0);
}

// C: mon.c:2870-2871 (lifesaved_monster: a saved pet is wary, wary_dog),
// dog.c:1319, 1336 wary_dog (its master killed it, edog->killed_by_u: no longer tame;
// abuse 0, so !rn2(1) leaves it peaceful)
#[test]
fn a_pet_its_master_killed_is_wary_when_its_amulet_saves_it() {
    let (mut w, orc) = hero_and("hill orc");
    w.newedog(orc);
    w.initedog(orc, true);
    give_worn(
        &mut w,
        orc,
        K::AMULET_OF_LIFE_SAVING,
        Buc::Uncursed,
        0,
        WornMask::W_AMUL,
    );
    let lines = said(&mut w, |w, ev| w.xkilled(orc, XKILL_GIVEMSG, ev));
    let m = &w.arena.actors[orc];
    assert!(m.hp > 0 && !m.is_dead, "{lines:?}");
    assert_eq!((m.tameness, m.is_tame, m.is_peaceful), (0, false, true));
    let tail = &lines[lines.len() - 2..];
    assert_eq!(
        tail,
        [
            "The hill orc seems unable to look you in the eye.",
            "The hill orc is no longer tame.",
        ],
        "{lines:?}"
    );
}

// C: mon.c:2875-2881 (a genocided species dies again), mon.c:3557-3560
// ("Maybe not..." only for one the hero does not see)
#[test]
fn an_unseen_saved_monster_is_maybe_not_dead() {
    let (mut w, orc) = hero_and("hill orc");
    give_worn(
        &mut w,
        orc,
        K::AMULET_OF_LIFE_SAVING,
        Buc::Uncursed,
        0,
        WornMask::W_AMUL,
    );
    gear::blind_hero(&mut w);
    let lines = said(&mut w, |w, ev| w.xkilled(orc, XKILL_GIVEMSG, ev));
    assert_eq!(lines, ["You kill it!", "Maybe not..."]);
}

// C: mon.c:3664-3665 (luck -1 for a pet), mon.c:3706-3712 (adjalign(-15),
// distant thunder), mon.c:3522-3523 (the pet knows its killer)
#[test]
fn a_killed_pet_costs_luck_and_alignment() {
    let (mut w, dog) = hero_and("little dog");
    let m = &mut w.arena.actors[dog];
    (m.is_tame, m.tameness, m.is_peaceful, m.malign) = (true, 10, true, 0);
    m.mon.edog = Some(Default::default());
    (w.player_luck, w.alignment_record) = (0, 10);
    // the gift, the peaceful's rn2(2), corpse_chance
    w.attach_open_tape(w_tape(&[("rn2", 6, 1), ("rn2", 3, 1), ("rn2", 2, 1)]));
    let lines = said(&mut w, |w, ev| w.xkilled(dog, XKILL_GIVEMSG, ev));
    assert_eq!(
        lines.first().map(String::as_str),
        Some("You kill the poor little dog!")
    );
    assert!(
        lines
            .iter()
            .any(|l| l == "You hear the rumble of distant thunder..."),
        "{lines:?}"
    );
    assert_eq!(w.player_luck, -1);
    assert_eq!(w.alignment_record, -5);
    assert!(w.arena.actors[dog].mon.edog.as_ref().unwrap().killed_by_u);
}

// C: mon.c:3646-3663 (a peaceful human is murder: luck -2, telepathy lost),
// mon.c:3664 (and a peaceful one costs luck on rn2(2) == 0)
#[test]
fn killing_a_peaceful_human_is_murder() {
    let (mut w, watchman) = hero_and("watchman");
    let m = &mut w.arena.actors[watchman];
    (m.is_peaceful, m.malign) = (true, -3);
    w.player_luck = 0;
    w.set_intrinsic(
        nethacked_data::Prop::Telepat,
        nethacked_data::props::intrinsic::FROMOUTSIDE,
    );
    w.attach_open_tape(w_tape(&[("rn2", 6, 1), ("rn2", 3, 1), ("rn2", 2, 0)]));
    let lines = said(&mut w, |w, ev| w.xkilled(watchman, XKILL_GIVEMSG, ev));
    assert!(lines.iter().any(|l| l == "You murderer!"), "{lines:?}");
    assert_eq!(w.player_luck, -3, "-2 for the murder, -1 for the peaceful");
    let telepat = w.hero_props.get(nethacked_data::Prop::Telepat).intrinsic;
    assert_eq!(telepat & nethacked_data::props::intrinsic::INTRINSIC, 0);
}

// C: mon.c:3584-3612 (the gift: rn2(6), no food, nothing big from a small one)
#[test]
fn a_small_monster_leaves_no_big_gift() {
    let mut gifts = 0;
    for seed in 0..120u64 {
        let (mut w, newt) = hero_and("newt");
        w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
        let at = w.arena.actors[newt].coord;
        said(&mut w, |w, ev| w.xkilled(newt, XKILL_GIVEMSG, ev));
        for id in w.arena.items_at_floor(at) {
            let item = &w.arena.items[id];
            if item.is_corpse() {
                continue;
            }
            gifts += 1;
            assert_ne!(item.class, nethacked_sim::ItemClass::Food, "seed {seed}");
            let big = w
                .otyp(id)
                .is_some_and(|k| nethacked_data::items::ITEM_BIG[k.index()]);
            assert!(
                w.otyp(id) == Some(K::FIGURINE) || (item.weight <= 30 && !big),
                "seed {seed}"
            );
        }
    }
    assert!(gifts > 0, "no gift in 120 kills");
}

// C: mon.c:3255-3262 (mondied), mon.c:3245-3248 (corpse_chance: rn2(2 + 1)
// for a tiny one)
#[test]
fn a_pet_killed_out_of_sight_is_a_sad_feeling() {
    let (mut w, kitten) = hero_and("kitten");
    let m = &mut w.arena.actors[kitten];
    (m.is_tame, m.tameness, m.is_peaceful) = (true, 10, true);
    gear::blind_hero(&mut w);
    let how = KilledHow::Attack(DamageType::Phys);
    let lines = said(&mut w, |w, ev| w.monkilled(kitten, Some(""), how, ev));
    assert_eq!(
        lines,
        ["You have a sad feeling for a moment, then it passes."]
    );
}

// C: mon.c:951-955 minliquid (iflags.sad_feeling of a pet the hero does not
// see), mon.c:3088-3101 mondead, mon.c:3495 and 3563-3564 xkilled
#[test]
fn a_pet_dead_in_water_or_lava_out_of_sight_is_a_sad_feeling() {
    use nethacked_types::Tile;
    let sad = "You have a sad feeling for a moment, then it passes.";
    // a kitten drowns in its own move (mondied); a brown mold, which never
    // moves, burns in mcalcdistress (xkilled)
    for (name, tile) in [
        ("kitten", Tile::Pool { frozen: false }),
        ("brown mold", Tile::Lava),
    ] {
        let (mut w, pet) = hero_and(name);
        let m = &mut w.arena.actors[pet];
        (m.is_tame, m.tameness, m.is_peaceful, m.movement) = (true, 10, true, 12);
        w.level.set_tile(w.arena.actors[pet].coord, tile);
        gear::blind_hero(&mut w);
        let lines = pack_hero::act(&mut w, nethacked_sim::ActionAst::Wait);
        assert!(w.arena.actors.get(pet).is_none_or(|m| m.hp == 0), "{name}");
        assert_eq!(
            lines.iter().filter(|l| *l == sad).count(),
            1,
            "{name}: {lines:?}"
        );
    }
}

// C: mon.c:3270-3282 mongone; steal.c:852 mdrop_special_objs (rn2(100) of
// obj_resists for every other object)
#[test]
fn a_monster_that_goes_leaves_only_what_resists() {
    let (mut w, orc) = hero_and("hill orc");
    let at = w.arena.actors[orc].coord;
    give_worn(
        &mut w,
        orc,
        K::ORCISH_HELM,
        Buc::Uncursed,
        0,
        WornMask::W_ARMH,
    );
    let pack = w.minvent(orc).len();
    w.attach_tape(w_tape(&[("rn2", 100, 50)]));
    said(&mut w, |w, ev| w.mongone(orc, ev));
    assert_eq!(w.tape_left(), 0);
    assert_eq!(pack, 1);
    assert!(floor(&w, at).is_empty(), "nothing resisted");
    assert_eq!(w.arena.actors[orc].hp, 0);
    assert!(w.fmon().contains(&orc), "it stays until dmonsfree");
    assert_eq!(w.ending.died.get(&Pm::HILL_ORC), None, "it did not die");
}

// C: mon.c:4596 healmon (the maximum grows only by `overheal`)
#[test]
fn healmon_raises_the_maximum_only_by_overheal() {
    let (mut w, orc) = hero_and("hill orc");
    let m = &mut w.arena.actors[orc];
    (m.hp, m.max_hp) = (5, 10);
    assert_eq!(w.healmon(orc, 20, 0), 5);
    assert_eq!(
        (w.arena.actors[orc].hp, w.arena.actors[orc].max_hp),
        (10, 10)
    );
    assert_eq!(w.healmon(orc, 20, 3), 3);
    assert_eq!(
        (w.arena.actors[orc].hp, w.arena.actors[orc].max_hp),
        (13, 13)
    );
    w.arena.actors[orc].hp = 2;
    assert_eq!(w.healmon(orc, 4, 3), 4, "below the maximum nothing more");
    assert_eq!(w.arena.actors[orc].max_hp, 13);
}

// C: steal.c:814-846 mdrop_obj (the line only when asked and seen)
#[test]
fn mdrop_obj_speaks_only_when_asked_and_seen() {
    let (mut w, orc) = hero_and("hill orc");
    let helm = give_worn(
        &mut w,
        orc,
        K::ORCISH_HELM,
        Buc::Uncursed,
        0,
        WornMask::W_ARMH,
    );
    assert!(said(&mut w, |w, ev| w.mdrop_obj(orc, helm, false, ev)).is_empty());
    assert_eq!(
        w.arena.items[helm].location,
        ItemLocation::Floor(w.arena.actors[orc].coord)
    );
    let dagger = gear::give(&mut w, orc, K::ORCISH_DAGGER, Buc::Uncursed, 0);
    let lines = said(&mut w, |w, ev| w.mdrop_obj(orc, dagger, true, ev));
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with("The hill orc drops "), "{lines:?}");
    let shield = gear::give(&mut w, orc, K::SMALL_SHIELD, Buc::Uncursed, 0);
    gear::blind_hero(&mut w);
    assert!(said(&mut w, |w, ev| w.mdrop_obj(orc, shield, true, ev)).is_empty());
}

// C: mkobj.c:2192 (save_mtraits: the traits lose MON_DETACH), GR4-11
#[test]
fn a_saved_and_revived_monster_is_not_detached() {
    let (mut w, troll) = hero_and("troll");
    let at = w.arena.actors[troll].coord;
    // a troll's corpse keeps its traits, and it always leaves one
    w.attach_open_tape(w_tape(&[("rn2", 6, 1)]));
    said(&mut w, |w, ev| w.xkilled(troll, XKILL_GIVEMSG, ev));
    let corpse = w.arena.items_at_floor(at)[0];
    let traits = w.arena.items[corpse]
        .saved_monster_traits
        .as_ref()
        .expect("traits");
    assert_eq!(traits.actor.mon.mstate & nethacked_arena::MON_DETACH, 0);
    assert_eq!(traits.actor.hp, 0);
}

use rand::SeedableRng;

// C: mon.c:3189-3196 (corpse_chance: a lich crumbles, with its line)
#[test]
fn a_lich_crumbles_into_dust() {
    let (mut w, lich) = hero_and("lich");
    let at = w.arena.actors[lich].coord;
    w.attach_open_tape(w_tape(&[("rn2", 6, 1)]));
    let lines = said(&mut w, |w, ev| w.xkilled(lich, XKILL_GIVEMSG, ev));
    assert_eq!(
        lines[..2],
        [
            "You destroy the lich!",
            "The lich's body crumbles into dust."
        ]
    );
    assert!(floor(&w, at).is_empty());
}

// C: mon.c:3666-3669 (a unicorn of her own alignment: luck -5)
#[test]
fn killing_a_coaligned_unicorn_feels_guilty() {
    let (mut w, unicorn) = hero_and("gray unicorn");
    w.player_luck = 0;
    w.arena.actors[unicorn].malign = 0;
    let lines = said(&mut w, |w, ev| w.xkilled(unicorn, XKILL_GIVEMSG, ev));
    assert!(lines.iter().any(|l| l == "You feel guilty..."), "{lines:?}");
    assert_eq!(w.player_luck, -5);
}

// C: mon.c:2561 relmon (to the migrating monsters, with its pack)
#[test]
fn a_monster_that_migrates_takes_its_pack() {
    let (mut w, orc) = hero_and("hill orc");
    give_worn(
        &mut w,
        orc,
        K::ORCISH_HELM,
        Buc::Uncursed,
        0,
        WornMask::W_ARMH,
    );
    w.relmon(orc, Some(nethacked_sim::mon_types::MonList::Migrating));
    assert!(w.arena.actors.get(orc).is_none(), "off the level");
    let m = w.migrating.last().expect("it migrates");
    assert_eq!(m.pack.len(), 1);
    assert!(!m.actor.is_dead);
}
