//! M6a Y4: what gate 2's review (GR20) found in the engine, each by the C
//! lines it cites.

#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/made.rs"]
mod support_made;
#[allow(dead_code)]
#[path = "support/turn.rs"]
mod turn;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::{ActionAst, Reply, RitualProgress};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, RoleId, WornMask};
use nethacked_i18n::{Locale, LockAct, LockWork, Messages};
use nethacked_sim::carry_over::{migr, Xlock};
use nethacked_sim::occupation::Occupation;
use nethacked_sim::question::PendingQuestion;
use nethacked_sim::{Buc, GameEvent, ObjectTimerKind, ObjectTimerTarget, SimulationWorld};
use nethacked_types::{
    Alignment, Attack, AttackType, BranchId, Coord, DamageType, Direction, DoorState, Tile,
    TrapType,
};
use rand::SeedableRng;

use walk::{at, drop_at, give, grant, room, set_trap, spawn, HERO};

const HERE: Coord = Coord::new_unchecked(HERO.0, HERO.1);
const WEST: Coord = Coord::new_unchecked(HERO.0 - 1, HERO.1);
const NEAR: Coord = Coord::new_unchecked(HERO.0 + 2, HERO.1);

fn lines(events: &[GameEvent]) -> Vec<String> {
    let text = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(text).collect()
}

fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    lines(&w.step_player_action(action))
}

fn has(said: &[String], text: &str) -> bool {
    said.iter().any(|l| l.contains(text))
}

fn reseed(w: &mut SimulationWorld, seed: u64) {
    w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
}

/// A quiet room whose hero of 200 hit points stands on `tile`.
fn on(tile: Tile) -> SimulationWorld {
    let mut w = room();
    turn::quiet(&mut w);
    w.moveloop.debug_mongen = false; // else makemon makes nobody
    w.level.set_tile(HERE, tile);
    let hero = w.player_id;
    let hero = &mut w.arena.actors[hero];
    (hero.hp, hero.max_hp) = (200, 200);
    w
}

fn saved_and_loaded(w: &SimulationWorld) -> SimulationWorld {
    let json = w.to_save_json().expect("a save");
    SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).expect("a load")
}

/// The attempt at the door in the east that something interrupted.
fn interrupted() -> Xlock {
    Xlock {
        door: Some(at(HERO.0 + 1, HERO.1)),
        picktyp: i32::from(K::SKELETON_KEY.0),
        chance: 50,
        usedtime: 1,
        ..Xlock::default()
    }
}

/// A hero with a key and that attempt, a locked door on each side.
fn picker() -> SimulationWorld {
    let mut w = room();
    let hero = w.player_id;
    give(&mut w, hero, K::SKELETON_KEY);
    for x in [HERO.0 + 1, HERO.0 - 2] {
        let door = Tile::Door {
            state: DoorState::Locked,
            trapped: false,
        };
        w.level.set_tile(at(x, HERO.1), door);
    }
    w.carry.xlock = interrupted();
    w
}

// C: hack.c:2936 domove_core, cmd.c reset_occupations
#[test]
fn a_step_ends_the_attempt_at_a_lock() {
    let mut stays = picker();
    assert!(has(
        &act(&mut stays, ActionAst::Apply(0)),
        "You resume your attempt at unlocking the door."
    ));
    let mut w = picker();
    act(&mut w, ActionAst::Move(Direction::West));
    assert_eq!(w.hero_coord(), WEST);
    assert_eq!(w.carry.xlock, Xlock::default());
    let said = act(&mut w, ActionAst::Apply(0));
    assert!(!has(&said, "You resume"), "{said:?}");
    assert_eq!(w.pending_question().unwrap().text, "In what direction?");
    act(&mut w, ActionAst::Answer(Reply::Text("h".into())));
    assert_eq!(w.pending_question().unwrap().text, "Unlock it?");
}

// C: hack.c:2918-2936 domove_core, also when domove_swap_with_pet refuses
#[test]
fn a_swap_with_a_pet_ends_it_too() {
    for boulder in [false, true] {
        let mut w = picker();
        let dog = spawn(&mut w, M::LITTLE_DOG, WEST);
        w.arena.actors[dog].tameness = 10;
        w.arena.actors[dog].is_peaceful = true;
        if boulder {
            // she stops: the pet cannot go where a boulder is
            drop_at(&mut w, HERE, K::BOULDER);
        }
        let said = act(&mut w, ActionAst::Move(Direction::West));
        assert_eq!(
            w.hero_coord(),
            if boulder { HERE } else { WEST },
            "{said:?}"
        );
        assert_eq!(w.carry.xlock, Xlock::default(), "{said:?}");
    }
}

// C: do.c:39-40 dodrop; `drop` answers ECMD_FAIL, which is not 0, too
#[test]
fn a_drop_ends_it_and_so_does_a_drop_that_fails() {
    for worn in [false, true] {
        let mut w = picker();
        let hero = w.player_id;
        let boots = give(&mut w, hero, K::LOW_BOOTS);
        if worn {
            w.setworn(Some(boots), WornMask::W_ARMF);
        }
        let idx = w.arena.items_carried_by(hero);
        let idx = idx.iter().position(|i| *i == boots).unwrap();
        let said = act(&mut w, ActionAst::Drop(idx));
        let kept = w.arena.items[boots].location == ItemLocation::CarriedBy(hero);
        assert_eq!(kept, worn, "{said:?}");
        assert_eq!(w.carry.xlock, Xlock::default(), "{said:?}");
    }
}

// C: mhitu.c:1340-1341 gulpmu
#[test]
fn an_engulfer_ends_it() {
    let mut w = picker();
    let fog = spawn(&mut w, M::FOG_CLOUD, WEST);
    let engulf = Attack {
        at: AttackType::Engulf,
        ad: DamageType::Phys,
        n: 1,
        d: 6,
    };
    let mut events = Vec::new();
    for _ in 0..20 {
        if !w.plight.uswallow {
            w.gulpmu(fog, &engulf, &mut events);
        }
    }
    assert!(w.plight.uswallow, "{events:?}");
    assert_eq!(w.carry.xlock, Xlock::default());
}

// C: lock.c:380 pick_lock; save.c saves no gx.xlock
#[test]
fn a_save_forgets_the_attempt() {
    let mut w = saved_and_loaded(&picker());
    let said = act(&mut w, ActionAst::Apply(0));
    assert!(!has(&said, "You resume"), "{said:?}");
    assert_eq!(w.pending_question().unwrap().text, "In what direction?");
    // but not what the engine saves of her work itself
    let mut w = picker();
    w.moveloop.occupation = Some(Occupation::PickingLock(LockAct::UnlockDoor));
    assert_eq!(saved_and_loaded(&w).carry.xlock, interrupted());
}

/// What is said when a confused hero, who carries the Master Key, takes the
/// trap off a box, over many seeds.
fn disarms(role: RoleId, buc: Buc) -> Vec<String> {
    let scene = |seed| {
        let mut w = room();
        reseed(&mut w, seed);
        w.role_id = Some(role);
        let hero = w.player_id;
        let key = give(&mut w, hero, K::SKELETON_KEY);
        w.arena.items[key].artifact_id = Some("ART_MASTER_KEY_OF_THIEVERY".into());
        w.arena.items[key].buc = buc;
        let b = drop_at(&mut w, HERE, K::LARGE_BOX);
        w.arena.items[b].trapped = true;
        w.hero.afflictions.transient.confused = 1000;
        act(&mut w, ActionAst::Untrap(HERE));
        act(&mut w, ActionAst::Answer(Reply::Yes));
        match w.pending_question() {
            Some(_) => act(&mut w, ActionAst::Answer(Reply::Yes)),
            None => Vec::new(),
        }
    };
    (0..40).flat_map(scene).collect()
}

// C: trap.c:5867 untrap_box; artifact.c is_magic_key
#[test]
fn an_uncursed_master_key_forces_a_trap_for_a_rogue_only() {
    let said = disarms(RoleId::Rogue, Buc::Uncursed);
    assert!(has(&said, "You disarm it!") && !has(&said, "You set it off!"));
    for (role, buc) in [
        (RoleId::Rogue, Buc::Cursed),
        (RoleId::Valkyrie, Buc::Uncursed),
    ] {
        assert!(has(&disarms(role, buc), "You set it off!"), "{role:?}");
    }
}

const THRONE: Tile = Tile::Throne { looted: false };

fn throne(w: &SimulationWorld) -> bool {
    matches!(w.level.get_tile(HERE), Tile::Throne { .. })
}

/// Sits on the throne of `base` with each seed. Where `asks` finds its
/// question open, `answer` is given, also after a save and a load, until none
/// is left. Checks that the time passes once, after it, and returns how often
/// the throne stayed and vanished.
fn seated(
    base: &SimulationWorld,
    asks: fn(&PendingQuestion) -> bool,
    answer: &Reply,
) -> (usize, usize) {
    let (mut stays, mut gone) = (0, 0);
    for seed in 0..3000 {
        let mut w = base.clone();
        reseed(&mut w, seed);
        let turn = w.scheduler.turn;
        act(&mut w, ActionAst::Sit);
        if !w.pending.as_ref().is_some_and(asks) {
            continue;
        }
        while w.pending.is_some() {
            assert!(throne(&w), "it vanishes after the last answer");
            assert_eq!(w.scheduler.turn, turn, "C is still in the command");
            if seed % 2 == 0 {
                w = saved_and_loaded(&w);
            }
            let said = act(&mut w, ActionAst::Answer(answer.clone()));
            assert_eq!(has(&said, "in a puff of logic."), !throne(&w));
        }
        assert_eq!(w.scheduler.turn, turn + 1, "the move is spent once");
        match throne(&w) {
            true => stays += 1,
            false => gone += 1,
        }
    }
    // !rn2(3), drawn once
    assert!(stays > gone && gone * 6 > stays, "{stays} and {gone}");
    (stays, gone)
}

// C: sit.c throne_sit_effect, case 11, and dosit's ECMD_TIME
#[test]
fn a_controlled_teleport_from_a_throne_takes_its_move() {
    let mut base = on(THRONE);
    grant(&mut base, Prop::TeleportControl);
    let place = |q: &PendingQuestion| matches!(q, PendingQuestion::Position(_));
    seated(&base, place, &Reply::Position(at(6, 6)));
    seated(&base, place, &Reply::Quit);
}

// C: sit.c throne_sit_effect, case 12
#[test]
fn a_throne_waits_for_the_last_menu_of_its_insight() {
    let mut base = on(THRONE);
    let hero = base.player_id;
    for kind in [
        K::DAGGER,
        K::LONG_SWORD,
        K::LOW_BOOTS,
        K::WAN_SLEEP,
        K::MACE,
    ] {
        let item = give(&mut base, hero, kind);
        base.arena.items[item].obj.known = false;
    }
    let menu = |q: &PendingQuestion| matches!(q, PendingQuestion::Identify(_));
    seated(&base, menu, &Reply::Picks(vec![(0, 1)]));
    seated(&base, menu, &Reply::Quit);
}

// C: sit.c:196, `gi.invent` holds the gold too
#[test]
fn gold_alone_is_a_pack_for_the_insight() {
    let known = |gold| {
        (0..400).any(|seed| {
            let mut w = on(THRONE);
            w.player_gold = gold;
            reseed(&mut w, seed);
            let said = act(&mut w, ActionAst::Sit);
            let line = "You have already identified all of your possessions.";
            has(&said, "You are granted an insight!") && has(&said, line)
        })
    };
    assert!(known(10) && !known(0));
}

/// A corpse of `species` under the floor at `NEAR`, its timer about to run out.
fn buried(species: &str, kind: ObjectTimerKind) -> (SimulationWorld, ItemId) {
    let mut w = on(Tile::Room);
    let body = w
        .ruleset
        .create_corpse_record(species, ItemLocation::Buried(NEAR))
        .unwrap();
    let body = w.arena.spawn_item(body);
    let target = ObjectTimerTarget::Active(body);
    w.start_object_timer(target, kind, 1).unwrap();
    (w, body)
}

fn waits(w: &mut SimulationWorld) -> Vec<String> {
    (0..2).flat_map(|_| act(w, ActionAst::Wait)).collect()
}

// C: zap.c revive, zombie_can_dig; do.c revive_corpse
#[test]
fn a_buried_zombie_digs_itself_out() {
    for (species, kind) in [
        ("human", ObjectTimerKind::ZombifyMon),
        ("troll", ObjectTimerKind::ReviveMonster),
    ] {
        let (mut w, body) = buried(species, kind);
        let said = waits(&mut w);
        assert!(has(&said, "claws itself out of the ground!"), "{said:?}");
        assert!(!w.arena.items.contains_key(body));
        assert_eq!(w.level.traps[&NEAR].trap_type, TrapType::Pit);
        assert_eq!(w.arena.actors.len(), 2);
    }
}

// C: zap.c:954 revive, zombie_can_dig; a buried container leaves x at 0
#[test]
fn a_trap_hard_ground_or_a_box_holds_a_buried_zombie() {
    let hold: [fn(&mut SimulationWorld, ItemId); 3] = [
        |w, _| set_trap(w, NEAR, TrapType::Web),
        |w, _| w.level.set_tile(NEAR, Tile::Ice { was_moat: false }),
        |w, body| {
            let b = drop_at(w, NEAR, K::LARGE_BOX);
            w.arena.set_location(b, ItemLocation::Buried(NEAR));
            w.arena.set_location(body, ItemLocation::InContainer(b));
        },
    ];
    for hold in hold {
        let (mut w, body) = buried("human", ObjectTimerKind::ZombifyMon);
        hold(&mut w, body);
        let said = waits(&mut w);
        assert!(!has(&said, "claws itself"), "{said:?}");
        assert!(w.arena.items.contains_key(body));
        assert_eq!(w.arena.actors.len(), 1);
    }
}

// C: dokick.c drop_to, `u.uz.dlevel + 1`, in Sokoban, a branch that climbs, too
#[test]
fn what_falls_in_sokoban_goes_to_the_level_below() {
    for (branch, from) in [(BranchId::Sokoban, 2), (BranchId::DungeonsOfDoom, 3)] {
        let fell = (0..30).find_map(|seed| {
            let mut w = room();
            reseed(&mut w, seed);
            support_made::stand_on(&mut w, branch, from);
            let hero = w.player_id;
            give(&mut w, hero, K::DAGGER);
            grant(&mut w, Prop::Flying);
            set_trap(&mut w, HERE, TrapType::Hole);
            act(&mut w, ActionAst::Drop(0));
            w.carry.migrating_objs.first().cloned()
        });
        let fell = fell.expect("the dagger falls");
        assert_eq!(fell.dst, (branch as i16, from as i16 + 1));
        assert_eq!(fell.flags & 0xff, migr::RANDOM);
    }
}

/// A hero with a bell of `spe` charges, on the vibrating square or off it, and
/// a newt that sleeps near her; `change`, the ringing, the lines and whether
/// the newt sleeps on.
fn rings(
    (spe, buc, invoking): (i8, Buc, bool),
    change: impl FnOnce(&mut SimulationWorld),
) -> (Vec<String>, bool, bool) {
    let (said, w, newt, bell) = rung((spe, buc, invoking), change);
    let known = w.arena.items[bell].obj.known;
    (said, w.arena.actors[newt].mon.msleeping, known)
}

/// The same, with the world, the newt and the bell after it.
fn rung(
    (spe, buc, invoking): (i8, Buc, bool),
    change: impl FnOnce(&mut SimulationWorld),
) -> (Vec<String>, SimulationWorld, ActorId, ItemId) {
    let mut w = on(Tile::Room);
    support_made::stand_at_invocation(&mut w);
    w.vibrating_square = Some(if invoking { HERE } else { at(6, 6) });
    let hero = w.player_id;
    let bell = give(&mut w, hero, K::BELL_OF_OPENING);
    let item = &mut w.arena.items[bell];
    (item.enchantment, item.buc, item.obj.known) = (spe, buc, false);
    let newt = spawn(&mut w, M::NEWT, NEAR);
    w.arena.actors[newt].mon.msleeping = true;
    change(&mut w);
    let said = act(&mut w, ActionAst::Apply(0));
    (said, w, newt, bell)
}

// C: apply.c use_bell, `obj->age = svm.moves` of an uncursed charged one at
// the invocation position
#[test]
fn a_bell_moves_the_invocation_on_only_where_it_shrills() {
    let moved = |bell, buc, on_vs| {
        let (_, w, _, bell) = rung((bell, buc, on_vs), |w| w.scheduler.turn = 77);
        let rang = w.ritual_progress == RitualProgress::BellResounding;
        assert_eq!(rang, w.arena.items[bell].obj.age == 77);
        rang
    };
    assert!(moved(3, Buc::Uncursed, true) && moved(3, Buc::Blessed, true));
    assert!(!moved(0, Buc::Uncursed, true) && !moved(3, Buc::Cursed, true));
    assert!(!moved(3, Buc::Uncursed, false) && !moved(3, Buc::Blessed, false));
}

// C: apply.c use_bell, `if (wakem) wake_nearby(TRUE)`
#[test]
fn a_bell_wakes_who_sleeps_near() {
    let still = |_: &mut SimulationWorld| {};
    let (said, sleeps, known) = rings((3, Buc::Uncursed, true), still);
    assert!(has(&said, " issues an unsettling shrill sound..."));
    assert!(!sleeps && known);
    assert!(!rings((0, Buc::Uncursed, false), still).1);
    assert!(!rings((3, Buc::Cursed, false), still).1);
    let (said, sleeps, known) = rings((0, Buc::Uncursed, true), still);
    assert!(has(&said, "But it makes no sound."), "{said:?}");
    assert!(sleeps && known);
    // the charge opens or finds things, and wakes nobody
    assert!(rings((3, Buc::Uncursed, false), still).1);
    assert!(rings((3, Buc::Blessed, false), still).1);
}

// C: apply.c use_bell, `Underwater || (u.uswallow && ordinary)`
#[test]
fn a_bell_is_muffled_under_water() {
    let under = |w: &mut SimulationWorld| {
        w.level.set_tile(HERE, Tile::Water);
        w.plight.uinwater = true;
    };
    for spe in [0, 3] {
        let (said, sleeps, _) = rings((spe, Buc::Uncursed, false), under);
        assert!(has(&said, "But the sound is muffled."), "{said:?}");
        assert!(sleeps);
    }
}

// C: do_name.c:402-404 oname, of fountain.c dipfountain
#[test]
fn excalibur_in_the_off_hand_ends_two_weapon_combat() {
    let fountain = Tile::Fountain {
        looted: false,
        warned: false,
        blessed: false,
    };
    let mut base = on(fountain);
    let hero = base.player_id;
    base.arena.actors[hero].level = 5;
    base.arena.actors[hero].alignment = Alignment::Lawful;
    let sword = give(&mut base, hero, K::LONG_SWORD);
    let mace = give(&mut base, hero, K::MACE);
    base.set_uwep(Some(mace));
    base.set_uswapwep(Some(sword));
    base.set_twoweap(true);
    let pack = base.arena.items_carried_by(hero);
    let item_index = pack.iter().position(|i| *i == sword).unwrap();
    let given = (0..400).find_map(|seed| {
        let mut w = base.clone();
        reseed(&mut w, seed);
        act(
            &mut w,
            ActionAst::Dip {
                item_index,
                into_water: None,
            },
        );
        let said = act(&mut w, ActionAst::Answer(Reply::Yes));
        has(&said, "As the hand retreats, the fountain disappears!").then_some((w, said))
    });
    let (w, said) = given.expect("one in thirty");
    assert!(w.arena.items[sword].artifact_id.is_some());
    let line = "You can no longer wield two weapons at once.";
    assert!(has(&said, line), "{said:?}");
    assert!(!w.worn().twoweap());
}

/// The Ukrainian lines of a lock that a card picks name no other tool.
#[test]
fn picking_a_lock_names_no_tool_in_ukrainian() {
    let line = |work| Messages::lock_work(work, LockAct::PickLock, Locale::Uk);
    assert_eq!(line(LockWork::Succeed), "Вам вдається відкрити замок.");
    assert_eq!(line(LockWork::Stop), "Ви припиняєте спробу відкрити замок.");
}
