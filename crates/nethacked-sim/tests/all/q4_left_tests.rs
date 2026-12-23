//! M5c Q4: the calls the shops' cards left behind: the keeper who minds his weapon and tells
//! his name, the watch that sees a crime, the guard's words for gold, the Wizard's stairs,
//! and the ways of a shopkeeper and a priest who are covetous. C's lines are the expected ones.

use nethacked_arena::{ActorId, Emin, ItemId, ItemLocation, MSpeed};
use nethacked_data::{create_item_record, ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_dungeon::Stairway;
use nethacked_sim::{ActionAst, Direction, GameEvent, GoldUse, SimulationWorld};
use nethacked_types::{Buc, Locale, Tile};

use crate::elements_tests::lines;
use crate::m5c_query_tests::{at, keeper, priest, scene, spawn};

#[path = "support/made.rs"]
mod support_made;

/// The hero at `x`, `y` with an object of `kind` in her pack, unpaid if `unpaid`.
fn holds(w: &mut SimulationWorld, kind: K, unpaid: bool) -> (ItemId, usize) {
    let pack = ItemLocation::CarriedBy(w.player_id);
    let id = w
        .arena
        .spawn_item(create_item_record(kind, pack, Buc::Uncursed));
    let id = w.addinv_nomerge(id, &mut Vec::new());
    w.arena.items[id].obj.unpaid = unpaid;
    let idx = w.invent().iter().position(|&i| i == id).unwrap();
    (id, idx)
}

fn hero_at(w: &mut SimulationWorld, x: usize, y: usize) {
    let you = w.player_id;
    w.arena.actors[you].coord = at(x, y);
    w.move_update(false);
}

fn peaceful(w: &mut SimulationWorld, species: M, x: usize, y: usize) -> ActorId {
    let id = spawn(w, species, at(x, y));
    let m = &mut w.arena.actors[id];
    (
        m.is_peaceful,
        m.mon.msleeping,
        m.mon.mcanmove,
        m.mon.mcansee,
    ) = (true, false, true, true);
    m.mon.mspeed = MSpeed::Normal;
    id
}

// C: wield.c ready_weapon (:260)
#[test]
fn a_keeper_minds_his_unpaid_weapon() {
    for (unpaid, x, loc, want) in [
        (
            true,
            13,
            Locale::En,
            "Asidonhopo says \"You be careful with my dagger!\"",
        ),
        (
            true,
            13,
            Locale::Uk,
            "Asidonhopo каже: «Обережніше з моїм товаром (кинджал)!»",
        ),
        (false, 13, Locale::En, ""),
        (true, 20, Locale::En, ""), // out of the shop
    ] {
        let mut w = scene();
        keeper(&mut w, "Asidonhopo");
        hero_at(&mut w, x, 4);
        w.set_locale(loc);
        let (_, idx) = holds(&mut w, K::DAGGER, unpaid);
        let said = lines(&w.step_player_action(ActionAst::Wield(idx)));
        let has = said.iter().any(|l| l == want);
        let any = said.iter().any(|l| l.contains("Asidonhopo"));
        assert_eq!((has, any), (!want.is_empty(), !want.is_empty()), "{said:?}");
    }
}

// C: apply.c dorub (:1817), shk.c check_unpaid_usage
#[test]
fn an_unpaid_lamp_costs_its_fee_when_the_djinni_comes() {
    let mut w = scene();
    let shk = keeper(&mut w, "Asidonhopo");
    hero_at(&mut w, 13, 4);
    let (lamp, idx) = holds(&mut w, K::MAGIC_LAMP, true);
    w.arena.items[lamp].enchantment = 1;
    w.arena.items[lamp].buc = Buc::Blessed;
    w.set_uwep(Some(lamp));
    let debit = |w: &SimulationWorld| w.arena.actors[shk].mon.eshk.as_ref().unwrap().debit;
    while w.arena.items[lamp].name == "magic lamp" {
        assert_eq!(debit(&w), 0, "smoke is free");
        w.step_player_action(ActionAst::Rub(idx));
    }
    assert!(debit(&w) > 0);
}

// C: do_name.c do_mgivenname (:268)
#[test]
fn a_shopkeeper_tells_his_name() {
    let mut w = scene();
    let shk = keeper(&mut w, "Asidonhopo");
    hero_at(&mut w, 12, 4);
    let square = w.arena.actors[shk].coord;
    let name = |w: &mut SimulationWorld| {
        let mut events = Vec::new();
        w.do_mgivenname(square, "Fido", &mut events);
        lines(&events)
    };
    assert_eq!(name(&mut w), ["\"I'm Asidonhopo, not Fido.\""]);
    w.arena.actors[shk].mon.msleeping = true;
    assert_eq!(name(&mut w), ["Asidonhopo will not accept the name Fido."]);
}

// C: mon.c peacefuls_respond (:4182)
#[test]
fn the_watch_that_sees_a_crime_arrests_her() {
    let mut w = scene();
    hero_at(&mut w, 13, 4);
    w.level.is_dark = false;
    let victim = spawn(&mut w, M::GNOME, at(14, 4));
    let watch = peaceful(&mut w, M::WATCHMAN, 15, 4);
    let far = peaceful(&mut w, M::WATCH_CAPTAIN, 60, 15);
    let mut events = Vec::new();
    w.peacefuls_respond(victim, &mut events);
    let said = lines(&events);
    assert_eq!(said[0], "\"Halt!  You're under arrest!\"", "{said:?}");
    assert!(said.len() > 1, "angry_guards tells of it: {said:?}");
    for id in [watch, far] {
        assert!(!w.arena.actors[id].is_peaceful, "the whole watch is angry");
    }
}

// C: mon.c peacefuls_respond (:4205, :4215)
#[test]
fn a_quest_leader_shrugs_and_his_guardians_stand() {
    let role = |w: &SimulationWorld| nethacked_core::get_role_quest_config_or_default(&w.role_name);
    let quest = role(&scene());
    let id = |w: &SimulationWorld, n: &str| w.ruleset.monster(n).unwrap().id.unwrap();
    let level = |w: &SimulationWorld, m: M| w.ruleset.monster_by_id(m).unwrap().level;
    // `bystander` in the guardian's place: whether the leader is angry, and whether it flees
    let strike = |seed: u64, struck: &str, bystander: M| {
        let mut w = scene();
        w.rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(seed);
        hero_at(&mut w, 13, 4);
        let struck = id(&w, struck);
        let victim = spawn(&mut w, struck, at(14, 4));
        let leader = id(&w, quest.leader_name);
        let leader = peaceful(&mut w, leader, 15, 4);
        let bystander = peaceful(&mut w, bystander, 15, 5);
        w.peacefuls_respond(victim, &mut Vec::new());
        let actors = &w.arena.actors;
        (!actors[leader].is_peaceful, actors[bystander].is_fleeing)
    };
    let w = scene();
    // a humanoid who is no guardian, and no higher in level: `mlevel < rn2(10)`
    let (guardian, other) = (id(&w, quest.guardian_name), M::WOODLAND_ELF);
    assert!(level(&w, other) <= level(&w, guardian));
    for (struck, angry) in [("gnome", false), (quest.guardian_name, true)] {
        let mut others_fled = 0;
        for seed in 0..8 {
            assert_eq!(strike(seed, struck, guardian), (angry, false), "{seed}");
            others_fled += u32::from(strike(seed, struck, other).1);
        }
        assert!(others_fled > 0, "the draw lets another flee");
    }
}

// C: sounds.c maybe_gasp (:555-562)
#[test]
fn a_priest_and_an_angel_gasp_by_their_own_god() {
    let mut w = scene();
    let god = match w.arena.actors[w.player_id].alignment {
        nethacked_types::Alignment::Lawful => 1,
        nethacked_types::Alignment::Neutral => 0,
        nethacked_types::Alignment::Chaotic => -1,
        _ => panic!("a hero has a god"),
    };
    let other = if god == 1 { -1 } else { 1 };
    let p = priest(&mut w);
    let angel = spawn(&mut w, M::ANGEL, at(34, 5));
    for (align, renegade, gasps) in [
        (god, false, true),
        (god, true, false),
        (other, false, false),
        (other, true, true),
    ] {
        w.arena.actors[p].mon.epri.as_mut().unwrap().shralign = align;
        assert_eq!(w.maybe_gasp(p).is_some(), align == god);
        let m = &mut w.arena.actors[angel].mon;
        m.isminion = true;
        m.emin = Some(Emin {
            parentmid: m.m_id,
            min_align: align,
            renegade,
        });
        assert_eq!(w.maybe_gasp(angel).is_some(), gasps, "{align} {renegade}");
    }
}

// C: wizard.c strategy (:274), target_on (:255)
#[test]
fn a_covetous_keeper_or_priest_keeps_to_his_post() {
    let mut w = scene();
    let (shk, p) = (keeper(&mut w, "Asidonhopo"), priest(&mut w));
    let mut kinds = w.ruleset.monsters.iter();
    let lich = kinds.position(|d| d.id == Some(M::MASTER_LICH));
    for id in [shk, p] {
        assert!(w.newcham(id, lich, 0, false, &mut Vec::new()));
        w.arena.actors[id].hp = 1;
        assert_eq!(w.strategy(id), 0, "STRAT_NONE at his post");
    }
    // away from it he heals as any other
    w.arena.actors[shk].coord = at(20, 10);
    w.arena.actors[p].coord = at(21, 10);
    for id in [shk, p] {
        assert_ne!(w.strategy(id), 0);
    }
}

// C: dokick.c ghitm (:319, :352)
#[test]
fn a_guard_who_is_thrown_gold_says_what_she_still_owes() {
    // what is left in the open, a container's gold, his mood
    for (left, hidden, peaceful_guard, want) in [
        (5, 0, true, "\"Drop the rest and follow me.\""),
        (0, 7, true, "\"You still have hidden gold.  Drop it now.\""),
        (0, 0, true, "\"I'll take care of that; please move along.\""),
        (0, 0, false, "\"I'll take that; now get moving.\""),
    ] {
        let mut w = scene();
        hero_at(&mut w, 51, 4);
        let guard = peaceful(&mut w, M::GUARD, 52, 4);
        w.arena.actors[guard].mon.isgd = true;
        w.arena.actors[guard].is_peaceful = peaceful_guard;
        w.player_gold = 20 + left;
        if hidden > 0 {
            let (sack, _) = holds(&mut w, K::SACK, false);
            let inside = ItemLocation::InContainer(sack);
            let gold = create_item_record(K::GOLD_PIECE, inside, Buc::Uncursed);
            let gold = w.arena.spawn_item(gold);
            w.arena.items[gold].quantity = hidden;
        }
        let throw = GoldUse::Throw {
            count: Some(20),
            dir: Some(Direction::East),
        };
        let events = w.step_player_action(ActionAst::Gold(throw));
        let said = lines(&events);
        assert!(said.iter().any(|l| l == want), "{want}: {said:?}");
        assert_eq!(w.arena.actors[guard].is_peaceful, peaceful_guard);
    }
}

// C: teleport.c rloc (:1813), stairway_find_forwiz
#[test]
fn the_wizard_teleports_to_the_up_stairs() {
    let mut w = scene();
    let up = at(60, 10);
    w.level.set_tile(up, Tile::Stairs { up: true });
    w.level.stairs_up = up;
    // C stairway_add: the stair up of a level of the main dungeon
    support_made::made(&mut w);
    w.level.stairs.clear();
    w.level.stairs.push(Stairway {
        sx: up.x as i16,
        sy: up.y as i16,
        tolev: (0, 0),
        up: true,
        isladder: false,
        u_traversed: false,
    });
    let wiz = spawn(&mut w, M::WIZARD_OF_YENDOR, at(14, 4));
    w.arena.actors[wiz].mon.iswiz = true;
    assert!(w.rloc(wiz, 0, &mut Vec::new()));
    assert_eq!(w.arena.actors[wiz].coord, up);
}

// C: dungeon.c ceiling (:1722)
#[test]
fn what_is_thrown_up_in_a_shop_hits_the_shops_ceiling() {
    for (x, y, over) in [
        (13, 4, "the shop's ceiling"),
        (32, 5, "the temple's ceiling"),
        (52, 4, "the vault's ceiling"),
    ] {
        let mut w = scene();
        hero_at(&mut w, x, y);
        let (_, idx) = holds(&mut w, K::DAGGER, false);
        let up = ActionAst::Throw {
            item: idx,
            count: None,
            shotlimit: None,
            dir: Some(Direction::Up),
        };
        let said = lines(&w.step_player_action(up));
        assert!(said.iter().any(|l| l.contains(over)), "{over}: {said:?}");
    }
}

// C: mon.c monstone (:3367)
#[test]
fn she_jumps_out_of_a_digester_turned_to_stone() {
    let mut w = scene();
    hero_at(&mut w, 20, 12);
    let worm = spawn(&mut w, M::PURPLE_WORM, at(20, 12));
    (w.plight.ustuck, w.plight.uswallow) = (Some(worm), true);
    let mut events: Vec<GameEvent> = Vec::new();
    w.monstone(worm, &mut events);
    let said = lines(&events);
    let want = "You jump through an opening in the new statue of a purple worm.";
    assert!(said.iter().any(|l| l == want), "{said:?}");
    assert!(!w.plight.uswallow);
}

// C: do_wear.c select_off (:2737)
#[test]
fn slippery_unpaid_gloves_are_not_hers() {
    let mut w = scene();
    for (unpaid, whose) in [(true, "The"), (false, "Your")] {
        let (gloves, idx) = holds(&mut w, K::LEATHER_GLOVES, unpaid);
        w.setworn(Some(gloves), nethacked_data::WornMask::W_ARMG);
        w.set_itimeout(Prop::Glib, 20);
        let events = w.step_player_action(ActionAst::TakeOff(idx));
        let want = format!("{whose} gloves are too slippery to take off.");
        assert_eq!(lines(&events), [want]);
    }
}
