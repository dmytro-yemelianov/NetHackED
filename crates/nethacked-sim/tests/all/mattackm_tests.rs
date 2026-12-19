//! H2: a monster's attacks on another (C mhitm.c `mattackm`, `hitmm`,
//! `missmm`, `mdamagem`, `noises`, `explmm`), against the `mm-*` traces and
//! the rules C keeps in them.

#[path = "support/c_attack.rs"]
mod c_attack;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::ActorId;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_sim::mon_types::MAttk;
use nethacked_sim::oracle::{self, replay_calls, CallArgs, CallOutcome, CallReport, CallRet};
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::{Attack, AttackType, DamageType, Locale};
use rand::SeedableRng;

use c_attack::call_attack;
use walk::{at, give, grant, room, spawn, HERO};

const MM_TRACES: [&str; 5] = ["mm-phys", "mm-ston", "mm-drst", "mm-rust", "mm-fire"];

/// The attacker and the defender of a `call` line.
fn fighters(w: &SimulationWorld, a: &CallArgs) -> (ActorId, ActorId) {
    let magr = a.mon.expect("the attacker");
    (magr, a.actor(w, "mdef").expect("the defender"))
}

/// The loader puts C's Slimed timeout in `hero_props`, where the engine
/// keeps it in `hero.afflictions` (`slimed_left`): it is moved there, so the
/// fire of a fight burns the slime away (timeout.c burn_away_slime).
// gap of S7: the loader's, which stages none of hero.afflictions
fn stage_slimed(w: &mut SimulationWorld) {
    use nethacked_data::props::intrinsic::TIMEOUT;
    let left = w.uprop(Prop::Slimed).intrinsic & TIMEOUT;
    if left > 0 && w.slimed_left() == 0 {
        w.clear_intrinsic(Prop::Slimed, TIMEOUT);
        w.make_slimed(i64::from(left), None, &mut Vec::new());
    }
}

pub(crate) fn replay_mattackm(name: &str) -> CallReport {
    replay_calls(&oracle::load(name), "mattackm", |w, a| {
        let (magr, mdef) = fighters(w, a);
        // the traces' fights are dog_move's and fightm's: they aim at the
        // defender's square (dogmove.c:1148, mhitm.c:141), in movemon, where
        // svc.context.mon_moving is TRUE (allmain.c:210); the trace does not
        // record it
        w.attack.bhitpos = Some(w.arena.actors[mdef].coord);
        w.attack.notonhead = false;
        w.attack.mon_moving = true;
        stage_slimed(w);
        let mut events = Vec::new();
        let r = w.mattackm(magr, mdef, &mut events);
        CallOutcome::new(CallRet::Int(i64::from(r.0)), events)
    })
}

pub(crate) fn replay_mdamagem(name: &str) -> CallReport {
    replay_calls(&oracle::load(name), "mdamagem", |w, a| {
        let (magr, mdef) = fighters(w, a);
        // the trace records no gv.vis: mattackm sets it before the call
        // (mhitm.c:358); nor svc.context.mon_moving, TRUE in movemon
        w.attack.vis = w.mattackm_vis(magr, mdef);
        w.attack.mon_moving = true;
        stage_slimed(w);
        let mut events = Vec::new();
        let dieroll = a.int("dieroll") as i32;
        let r = w.mdamagem(magr, mdef, &call_attack(a), None, dieroll, &mut events);
        CallOutcome::new(CallRet::Int(i64::from(r.0)), events)
    })
}

// C: mhitm.c mattackm, mdamagem
#[test]
fn every_mattackm_and_mdamagem_call_of_the_mm_traces_agrees_up_to_its_first_stub() {
    let mut agreed = 0;
    for name in MM_TRACES {
        for r in [replay_mattackm(name), replay_mdamagem(name)] {
            assert!(r.calls > 0, "{name}: {}", r.summary());
            assert!(r.differed.is_empty(), "{name}: {}", r.summary());
            agreed += r.agreed;
        }
    }
    assert!(
        agreed > 0,
        "the calls that enter no stub agree in everything"
    );
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// A lit room in English whose monsters have hit points to spare.
fn arena() -> SimulationWorld {
    let mut w = room();
    w.set_locale(Locale::En);
    w
}

fn tough(w: &mut SimulationWorld, species: M, c: nethacked_types::Coord) -> ActorId {
    let mon = spawn(w, species, c);
    let m = &mut w.arena.actors[mon];
    (m.hp, m.max_hp) = (1_000, 1_000);
    mon
}

/// One blow of `magr` at `mdef`, aimed at its square as `fightm` aims it.
fn fight(w: &mut SimulationWorld, magr: ActorId, mdef: ActorId) -> (MAttk, Vec<String>) {
    w.attack.bhitpos = Some(w.arena.actors[mdef].coord);
    w.attack.notonhead = false;
    let mut events = Vec::new();
    let r = w.mattackm(magr, mdef, &mut events);
    (r, lines(&events))
}

// C: dogmove.c dog_move (dogmove.c:1148-1166), mhitm.c mattackm (366)
#[test]
fn the_pet_and_its_victim_take_turns_as_in_c() {
    let mut w = arena();
    let dog = tough(&mut w, M::LITTLE_DOG, at(HERO.0 + 2, HERO.1));
    w.newedog(dog);
    w.initedog(dog, true);
    let jackal = tough(&mut w, M::JACKAL, at(HERO.0 + 3, HERO.1));
    let now = w.scheduler.turn as i64;
    let round = |w: &SimulationWorld, seed: u64, moved: bool| {
        let mut w = w.clone();
        w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
        w.arena.actors[jackal].mon.mlstmv = if moved { now } else { now - 1 };
        let mut events = Vec::new();
        w.dog_move(dog, false, &mut events);
        // the fight is the pet's move this turn
        assert_eq!(w.arena.actors[dog].mon.mlstmv, now, "seed {seed}");
        let said = lines(&events);
        let hit = said.iter().any(|l| l.ends_with("bites the jackal."));
        let back = said.iter().any(|l| l.starts_with("The jackal"));
        (hit, back)
    };
    let fresh: Vec<_> = (0..40).map(|seed| round(&w, seed, false)).collect();
    assert!(
        fresh.iter().any(|&(_, back)| back),
        "the jackal strikes back"
    );
    assert!(
        fresh.iter().all(|&(hit, back)| hit || !back),
        "only a jackal that was hit strikes back"
    );
    // one that has moved this turn waits for its own turn
    assert!((0..40).all(|seed| !round(&w, seed, true).1));
}

// C: mhitm.c mattackm (mhitm.c:456-472)
#[test]
fn a_pudding_hit_with_iron_divides() {
    let mut w = arena();
    let orc = tough(&mut w, M::HILL_ORC, at(HERO.0 + 2, HERO.1));
    let dagger = give(&mut w, orc, K::ORCISH_DAGGER);
    w.arena.actors[orc].mon.mw = Some(dagger);
    let pudding = tough(&mut w, M::BROWN_PUDDING, at(HERO.0 + 3, HERO.1));
    let puddings = |w: &SimulationWorld| {
        let of = |id: ActorId| {
            w.ruleset
                .monster_for_actor(&w.arena.actors[id])
                .and_then(|d| d.id)
        };
        w.arena
            .actors
            .keys()
            .filter(|&id| of(id) == Some(M::BROWN_PUDDING))
            .count()
    };
    let mut divided = false;
    for seed in 0..40 {
        let mut w = w.clone();
        w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
        let (_, said) = fight(&mut w, orc, pudding);
        let hit = said.iter().any(|l| l.starts_with("The hill orc hits"));
        let divides =
            said.contains(&"The brown pudding divides as the hill orc hits it!".to_string());
        assert_eq!(hit, divides, "seed {seed}: {said:?}");
        assert_eq!(puddings(&w), 1 + usize::from(divides), "seed {seed}");
        divided |= divides;
    }
    assert!(divided, "an iron blade divides it");
    // a cancelled pudding does not divide
    w.arena.actors[pudding].is_cancelled = true;
    for seed in 0..20 {
        let mut w = w.clone();
        w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
        fight(&mut w, orc, pudding);
        assert_eq!(puddings(&w), 1, "seed {seed}");
    }
}

// C: mhitm.c noises (mhitm.c:27-38)
#[test]
fn noises_are_heard_unseen() {
    let mut w = arena();
    grant(&mut w, Prop::Blinded);
    let jackal = tough(&mut w, M::JACKAL, at(HERO.0 + 6, HERO.1));
    let newt = tough(&mut w, M::NEWT, at(HERO.0 + 7, HERO.1));
    let heard = |said: &[String]| {
        said.iter()
            .filter(|l| l.starts_with("You hear"))
            .cloned()
            .collect::<Vec<_>>()
    };
    let far = "You hear some noises in the distance.".to_string();
    assert_eq!(heard(&fight(&mut w, jackal, newt).1), [far.clone()]);
    // as far, within ten turns: nothing new
    w.scheduler.turn += 10;
    assert!(heard(&fight(&mut w, jackal, newt).1).is_empty());
    w.scheduler.turn += 1;
    assert_eq!(heard(&fight(&mut w, jackal, newt).1), [far]);
    // nearer: heard at once
    w.arena.actors[jackal].coord = at(HERO.0 + 2, HERO.1);
    w.arena.actors[newt].coord = at(HERO.0 + 3, HERO.1);
    let near = "You hear some noises.".to_string();
    assert_eq!(heard(&fight(&mut w, jackal, newt).1), [near]);
    // the deaf hear nothing
    w.scheduler.turn += 20;
    grant(&mut w, Prop::Deaf);
    assert!(heard(&fight(&mut w, jackal, newt).1).is_empty());
}

// C: mhitm.c mdisplacem (mhitm.c:222-247)
#[test]
fn a_golem_that_displaces_a_cockatrice_turns_to_stone() {
    let mut w = arena();
    let cockatrice = tough(&mut w, M::COCKATRICE, at(HERO.0 + 3, HERO.1));
    let push = |w: &SimulationWorld, species: M| {
        let mut w = w.clone();
        let pusher = tough(&mut w, species, at(HERO.0 + 2, HERO.1));
        for seed in 0..20 {
            let mut twin = w.clone();
            twin.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
            let mut events = Vec::new();
            let r = twin.mdisplacem(pusher, cockatrice, false, &mut events);
            if r != MAttk::MISS {
                return (twin, pusher, r, lines(&events));
            }
        }
        panic!("one push in seven fails, not twenty");
    };
    // a flesh golem becomes a stone golem: no damage while it changes
    // (mon_to_stone, mon.c:3753-3756)
    let (w2, golem, r, said) = push(&w, M::FLESH_GOLEM);
    assert_eq!(r, MAttk::HIT);
    assert!(!w2.arena.actors[golem].is_dead, "{said:?}");
    assert_eq!(
        said,
        ["The flesh golem solidifies...", "Now it's a stone golem."]
    );
    // anything else turns to stone, in sight
    let (w3, jackal, r, said) = push(&w, M::JACKAL);
    assert_eq!(r, MAttk::AGR_DIED);
    assert!(w3.arena.actors[jackal].is_dead);
    assert!(
        said.contains(&"The jackal turns to stone!".to_string()),
        "{said:?}"
    );
}

// C: mon.c hideunder (mon.c:4794-4796), mhitm.c mattackm (mhitm.c:342-347):
// the hider seen going under is told to emerge; another is "suddenly"
// noticed.
#[test]
fn a_hider_seen_going_under_emerges_from_hiding() {
    use nethacked_arena::ItemLocation;
    use nethacked_data::create_item_record;
    let mut w = arena();
    let hide = |w: &mut SimulationWorld, x: usize| {
        let c = at(x, HERO.1 + 1);
        let dagger = create_item_record(
            K::DAGGER,
            ItemLocation::Floor(c),
            nethacked_sim::Buc::Uncursed,
        );
        w.arena.spawn_item(dagger);
        let snake = tough(w, M::GARTER_SNAKE, c);
        w.arena.actors[snake].mon.m_id = x as u32; // walk::spawn gives none
        let mut events = Vec::new();
        assert!(w.hideunder(snake, &mut events), "{:?}", lines(&events));
        snake
    };
    let first = hide(&mut w, HERO.0 - 2);
    let second = hide(&mut w, HERO.0 + 2);
    let jackal = tough(&mut w, M::JACKAL, at(HERO.0 + 2, HERO.1 + 2));
    let (_, said) = fight(&mut w, jackal, second);
    assert_eq!(
        said.first().map(String::as_str),
        Some("The garter snake emerges from hiding.")
    );
    let jackal = tough(&mut w, M::JACKAL, at(HERO.0 - 2, HERO.1 + 2));
    let (_, said) = fight(&mut w, jackal, first);
    assert_eq!(
        said.first().map(String::as_str),
        Some("Suddenly, you notice a garter snake.")
    );
}

// C: mhitm.c mdamagem (mhitm.c:1023, :1095-1111), makemon.c grow_up: the
// engulfer digests the form the defender had before the blow, though
// mondead gives a chameleon back its own; a wraith is a level, no less.
#[test]
fn a_chameleon_digested_in_wraith_form_gives_a_wraiths_level() {
    let mut w = arena();
    let worm = spawn(&mut w, M::PURPLE_WORM, at(HERO.0 + 3, HERO.1));
    let cham = spawn(&mut w, M::CHAMELEON, at(HERO.0 + 4, HERO.1));
    let own = w.arena.actors[cham].species.clone();
    let wraith = w
        .ruleset
        .monsters
        .iter()
        .position(|d| d.id == Some(M::WRAITH));
    assert!(w.newcham(cham, wraith, 0, false, &mut Vec::new()));
    w.arena.actors[cham].mon.cham = own;
    w.arena.actors[cham].hp = 1;
    let (level, max_hp) = (w.arena.actors[worm].level, w.arena.actors[worm].max_hp);
    let digest = Attack {
        at: AttackType::Engulf,
        ad: DamageType::Digest,
        n: 1,
        d: 10,
    };
    let r = w.mdamagem(worm, cham, &digest, None, 0, &mut Vec::new());
    assert!(r.contains(MAttk::DEF_DIED));
    let gained = w.arena.actors[worm].max_hp - max_hp;
    assert_eq!(w.arena.actors[worm].level, level + 1);
    assert!((1..=8).contains(&gained), "{gained}");
}
