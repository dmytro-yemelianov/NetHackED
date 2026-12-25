//! The C calls of the monsters' turn, death and talk (card Q3): a vault
//! guard's gold, an angry gesture a deaf hero sees, a hallucinated
//! currency, a hallucinated "someone", a minion's faith and the level a
//! kill gives.

use nethacked_arena::{ActorId, ActorSex, DLevel, Egd, Emin, Epri, Eshk, ItemLocation, MCoord};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_dungeon::{Rect, Room, RoomType};
use nethacked_sim::attributes::Attr;
use nethacked_sim::mdeath::XKILL_GIVEMSG;
use nethacked_sim::{ActionAst, EndHow, Killer, SimulationWorld};
use nethacked_types::{Alignment, Direction, Locale};

use crate::elements_tests::draw;
use crate::theft_tests::{carry, heroine, lines, thief};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

/// The room of `walk` in English, with a visible `species` on `(x, y)`.
fn one_monster(species: M, x: usize, y: usize) -> (SimulationWorld, ActorId) {
    let mut w = walk::room();
    w.set_locale(Locale::En);
    let mon = walk::spawn(&mut w, species, walk::at(x, y));
    let m = &mut w.arena.actors[mon];
    (m.mon.msleeping, m.mon.minvis, m.mon.perminvis) = (false, false, false);
    w.vision_recalc();
    (w, mon)
}

/// C steal.c:880-887: a vault guard's gold vanishes rather than drop; what
/// is left falls; a hero who does not spot him is told nothing.
// C: steal.c relobj
#[test]
fn a_vault_guards_gold_vanishes_rather_than_drop() {
    for blind in [false, true] {
        let (mut w, guard) = one_monster(M::GUARD, 22, 10);
        for id in w.minvent(guard) {
            w.arena.destroy_item(id);
        }
        w.arena.actors[guard].mon.isgd = true;
        let gold = walk::give(&mut w, guard, K::GOLD_PIECE);
        w.arena.items[gold].quantity = 40;
        let lamp = walk::give(&mut w, guard, K::OIL_LAMP);
        if blind {
            w.hero.afflictions.transient.blinded = 100;
        }
        let mut events = Vec::new();
        w.relobj(guard, 1, false, &mut events);
        let said = if blind {
            vec![]
        } else {
            vec!["The guard's gold vanishes.".to_string()]
        };
        assert_eq!(lines(&events), said);
        assert!(!w.arena.items.contains_key(gold), "the gold is gone");
        let at = w.arena.actors[guard].coord;
        assert_eq!(w.arena.items[lamp].location, ItemLocation::Floor(at));
    }
}

/// C monmove.c:108-117: a deaf hero sees a limbless monster shake its head
/// and one with arms wave them, with `mhis`. A snake's `mbodypart(HEAD)` is
/// "head" (polyself.c:2126, snake_parts); a blob has a "cerebral area"
/// (jelly_parts).
// C: monmove.c mon_yells
#[test]
fn a_deaf_hero_sees_the_angry_gesture_of_its_body() {
    let (mut w, snake) = one_monster(M::SNAKE, 22, 10);
    walk::grant(&mut w, Prop::Deaf);
    let mut events = Vec::new();
    w.mon_yells(snake, "Halt, thief!", &mut events);
    assert_eq!(lines(&events), ["A snake angrily shakes its head!"]);
    let (mut w, blob) = one_monster(M::ACID_BLOB, 22, 10);
    walk::grant(&mut w, Prop::Deaf);
    let mut events = Vec::new();
    w.mon_yells(blob, "Halt, thief!", &mut events);
    let said = lines(&events);
    assert!(
        said[0].ends_with("angrily shakes its cerebral area!"),
        "{said:?}"
    );
    let (mut w, watchman) = one_monster(M::WATCHMAN, 22, 10);
    w.arena.actors[watchman].sex = Some(ActorSex::Male);
    walk::grant(&mut w, Prop::Deaf);
    let mut events = Vec::new();
    w.mon_yells(watchman, "Halt, thief!", &mut events);
    assert_eq!(lines(&events), ["A watchman angrily waves his arms!"]);
}

/// C minion.c:309-330 and invent.c:1546-1553: a hallucinating hero hears the
/// demand in a currency of C's `rn2(21)`, after the demand's `rnd(80)`.
// C: invent.c currency
#[test]
fn a_hallucinating_hero_hears_a_demand_in_a_random_currency() {
    let (mut w, mon) = one_monster(M::ASMODEUS, 21, 10);
    let pid = w.player_id;
    w.arena.actors[pid].alignment = Alignment::Neutral;
    w.player_gold = 1000;
    w.progress.attr_base[Attr::Cha.index()] = 18;
    w.progress.attr_max[Attr::Cha.index()] = 18;
    w.arena.actors[mon].is_peaceful = true;
    w.hero.afflictions.transient.hallucinating = 100;
    w.attach_open_tape(vec![draw("rnd", &[80], 37), draw("rn2", &[21], 3)]);
    let mut events = Vec::new();
    w.demon_talk(mon, &mut events);
    assert_eq!(w.tape_left(), 0);
    let said = lines(&events);
    assert!(
        said[0].ends_with(" demands 370 buckazoids for safe passage."),
        "{said:?}"
    );
}

/// C do_name.c:879-881: the thief a blind, hallucinating hero cannot spot is
/// "someone" or "something" by `!rn2(2)`, drawn before what she takes.
// C: do_name.c x_monnam
#[test]
fn a_hallucinating_hero_is_robbed_by_someone_or_something() {
    for (roll, who) in [(0, "Someone"), (1, "Something")] {
        let mut w = heroine();
        carry(&mut w, K::WAN_SLEEP, false);
        let nymph = thief(
            &mut w,
            M::WOOD_NYMPH,
            nethacked_types::DamageType::StealItem,
        );
        w.level.no_teleport = true;
        w.hero.afflictions.transient.blinded = 100;
        w.hero.afflictions.transient.hallucinating = 100;
        w.attach_open_tape(vec![draw("rn2", &[2], roll)]);
        let mut events = Vec::new();
        w.steal(nymph, None, &mut events);
        assert_eq!(w.tape_left(), 0);
        let said = lines(&events);
        assert!(
            said.iter().any(|l| l.starts_with(&format!("{who} stole "))),
            "{said:?}"
        );
    }
}

/// C dogmove.c:754-771: a minion pet spares a peaceful priest of its own
/// god (`EMIN(mon)->min_align == EPRI(mtarg)->shralign`), not one of
/// another.
// C: dogmove.c score_targ
#[test]
fn a_minion_pet_spares_only_a_priest_of_its_own_god() {
    for (shralign, spared) in [(1, true), (-1, false)] {
        let (mut w, angel) = one_monster(M::ANGEL, 8, 8);
        w.newedog(angel);
        w.initedog(angel, true);
        let emin = Emin {
            min_align: 1,
            ..Emin::default()
        };
        (
            w.arena.actors[angel].mon.isminion,
            w.arena.actors[angel].mon.emin,
        ) = (true, Some(emin));
        let priest = walk::spawn(&mut w, M::ALIGNED_CLERIC, walk::at(12, 8));
        let epri = Epri {
            shralign,
            ..Epri::default()
        };
        let p = &mut w.arena.actors[priest];
        (p.is_peaceful, p.mon.ispriest, p.mon.epri) = (true, true, Some(epri));
        w.attach_open_tape(vec![]);
        let score = w.score_targ(angel, priest);
        assert_eq!(score == -5000, spared, "{shralign}: {score}");
    }
}

/// C mon.c:3673-3674 (`xkilled`): the kill's points go to `more_experienced`
/// and `newexplevel` raises the hero's level when they reach the next.
// C: mon.c xkilled
#[test]
fn a_kill_that_reaches_the_next_level_raises_it() {
    let (mut w, jackal) = one_monster(M::JACKAL, 21, 10);
    let pid = w.player_id;
    assert_eq!(w.arena.actors[pid].level, 1);
    w.progress.exp = 19;
    w.attach_open_tape(vec![]);
    let mut events = Vec::new();
    w.xkilled(jackal, XKILL_GIVEMSG, &mut events);
    let said = lines(&events);
    assert!(
        said.contains(&"Welcome to experience level 2.".to_string()),
        "{said:?}"
    );
    assert_eq!(w.arena.actors[pid].level, 2);
}

/// A keeper of the level of `w` whose post is at `post` (C `shkinit`).
fn keeper_of(w: &mut SimulationWorld, mon: ActorId, post: (i16, i16)) {
    let uz = DLevel {
        dnum: w.current_branch as i16,
        dlevel: w.depth as i16,
    };
    let m = &mut w.arena.actors[mon];
    (m.mon.isshk, m.is_peaceful) = (true, true);
    let mut eshk = Eshk::neweshk(m.mon.m_id);
    (eshk.shoplevel, eshk.shoproom) = (uz, ROOMOFFSET as i8);
    eshk.shk = MCoord {
        x: post.0,
        y: post.1,
    };
    m.mon.eshk = Some(eshk);
}

/// C monmove.c:1806-1812: `m_move` gives a shopkeeper, a guard and a priest
/// their own movers, after the covetous block, and no other monster. The
/// shopkeeper's is S1's `shk_move`: away from his shop he heads for his post
/// (shk.c:1859, `gx = eshkp->shk.x`), east, where the jackal heads for the
/// hero, west. A priest out of his temple (`pri_move` -1) steps as the others
/// do; the priest in his temple mills around his altar (temple_tests).
// C: monmove.c m_move
#[test]
fn only_a_shopkeeper_guard_or_priest_takes_its_own_step() {
    let (mut w, jackal) = one_monster(M::JACKAL, 26, 10);
    let _ = w.m_move(jackal, false, &mut Vec::new());
    assert_eq!(w.arena.actors[jackal].coord, walk::at(25, 10));
    for n in 0..3 {
        let (mut w, mon) = one_monster(M::JACKAL, 26, 10);
        let gdlevel = DLevel {
            dnum: w.current_branch as i16,
            dlevel: w.depth as i16,
        };
        let m = &mut w.arena.actors[mon].mon;
        (m.isshk, m.isgd, m.ispriest) = (n == 0, n == 1, n == 2);
        if n == 0 {
            keeper_of(&mut w, mon, (30, 10));
        }
        // a guard whose work is done (vault.c gd_move)
        let m = &mut w.arena.actors[mon].mon;
        let egd = *Egd::newegd(m.m_id);
        m.egd = (n == 1).then(|| {
            Box::new(Egd {
                gdlevel,
                gddone: true,
                ..egd
            })
        });
        let _ = w.m_move(mon, false, &mut Vec::new());
        if n == 0 {
            assert_eq!(w.arena.actors[mon].coord, walk::at(27, 10));
        }
        // gd_move parks him at <0,0> and lets him go
        let parked = w.arena.actors[mon].coord.x == 0;
        assert_eq!(parked && !w.arena.actors[mon].mon.isgd, n == 1, "{n}");
    }
}

/// C mon.c:2784: `m_detach` calls `shkgone` for a shopkeeper only, which
/// takes him from his shop's room (shk.c:405, `resident = 0`).
// C: mon.c m_detach
#[test]
fn only_a_dead_shopkeeper_is_gone_from_its_shop() {
    for isshk in [false, true] {
        let (mut w, mon) = one_monster(M::JACKAL, 21, 10);
        let shop = Room {
            rtype: SHOPBASE,
            ..Room::new(Rect::new(18, 8, 6, 5), RoomType::Normal)
        };
        w.level.set_rooms(vec![shop]);
        keeper_of(&mut w, mon, (21, 10));
        w.arena.actors[mon].mon.isshk = isshk;
        w.level.rooms[0].resident = Some(mon);
        w.xkilled(mon, XKILL_GIVEMSG, &mut Vec::new());
        let resident = w.level.rooms[0].resident;
        assert_eq!(resident, (!isshk).then_some(mon));
    }
}

/// C end.c:1234-1243: `really_done` settles the bills (`paybill`, `paygd`,
/// `clearpriests`) unless the game panicked; `finish_paybill` waits for the
/// bones. `clearpriests` (priest.c): a priest away from his shrine's level
/// is gone.
// C: end.c really_done
#[test]
fn the_end_settles_the_bills_unless_it_panicked() {
    for (how, settles) in [
        (EndHow::Quit, true),
        (EndHow::Escaped, true),
        (EndHow::Panicked, false),
    ] {
        let (mut w, priest) = one_monster(M::JACKAL, 26, 10);
        let shrlevel = DLevel { dnum: 0, dlevel: 9 };
        let m = &mut w.arena.actors[priest].mon;
        (m.ispriest, m.epri) = (
            true,
            Some(Epri {
                shrlevel,
                ..Epri::default()
            }),
        );
        // a peaceful guard out of his vault, the hero with gold (vault.c paygd)
        let guard = walk::spawn(&mut w, M::GUARD, walk::at(28, 10));
        let gdlevel = DLevel {
            dnum: w.current_branch as i16,
            dlevel: w.depth as i16,
        };
        let g = &mut w.arena.actors[guard];
        (g.mon.isgd, g.is_peaceful) = (true, true);
        g.mon.egd = Some(Box::new(Egd {
            gdlevel,
            ..*Egd::newegd(g.mon.m_id)
        }));
        w.player_gold = 5;
        w.hero_rooms.repo = Some((guard, w.hero_coord()));
        let _ = w.end_game(how, Killer::default());
        // paybill forgets the last taker, unless she escaped him (shk.c:2508)
        let forgets = how == EndHow::Quit;
        assert_eq!(w.hero_rooms.repo.is_none(), forgets, "{how:?} paybill");
        // a peaceful guard has no "right" to the hero's gold: he goes
        assert_eq!(w.arena.actors[guard].hp == 0, settles, "{how:?} paygd");
        assert_eq!(
            w.arena.actors[priest].hp == 0,
            settles,
            "{how:?} clearpriests"
        );
        // `finish_paybill`, which waits for the bones, gives him what she has left
        assert_eq!(w.player_gold, 5, "{how:?} finish_paybill");
    }
}

/// C hack.c:2724-2728: only a travelling hero's step looks for a path (`findtravelpath` makes
/// the travel map); a hero who is not rooted (`u_rooted`) steps.
// C: hack.c domove_core
#[test]
fn a_step_that_is_no_travel_seeks_no_path() {
    let (mut w, _) = one_monster(M::JACKAL, 26, 14);
    let from = w.hero_coord();
    w.step_player_action(ActionAst::Move(Direction::West));
    assert!(w.move_ctx.travelmap.is_none() && !w.move_ctx.travel);
    assert_eq!(w.hero_coord(), from.step(Direction::West).unwrap());
}
