//! P1: the pet of a new game, taming, abuse and a pet that comes back (C
//! dog.c `makedog`, `initedog`, `tamedog`, `dogfood`, `wary_dog`,
//! `abuse_dog`; sounds.c).

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{
    CharacterConfig, Gender, ItemKindId as K, MonsterSpeciesId as M, PetType, RaceId, RoleId,
    WornMask,
};
use nethacked_sim::mon_types::DogFood;
use nethacked_sim::oracle::{self, mon_by_id, mon_fields, Draw, Loader, Trace, TraceEvent};
use nethacked_sim::{ActionAst, Buc, Coord, Direction, SimulationWorld};
use nethacked_types::{Alignment, Locale};

#[path = "support/pack_hero.rs"]
#[allow(dead_code)] // the hero of this file is the one of `walk`
mod pack_hero;
#[path = "support/walk.rs"]
mod walk;
use pack_hero::{act, index, new_object};
use walk::{at, room, HERO};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

// ---- the traces ----

/// The world just before each `cmd` that starts a command of `t`, with the
/// index of its event.
fn before_each_command(t: &Trace, key: &str) -> Vec<(usize, SimulationWorld)> {
    let mut l = Loader::new(t);
    let mut out = Vec::new();
    for (i, e) in t.events.iter().enumerate() {
        l.apply_event(e);
        if matches!(e, TraceEvent::Cmd(c) if c == key) {
            out.push((i, l.world.clone()));
        }
    }
    out
}

/// What C did from event `i` on, up to the first state line: the draws after
/// the one at `site`, and the messages after it.
fn after_site(t: &Trace, i: usize, site: &str) -> (Vec<Draw>, Vec<String>) {
    let (mut draws, mut msgs, mut past) = (Vec::new(), Vec::new(), false);
    for e in &t.events[i..] {
        match e {
            TraceEvent::Rng(d) if past => draws.push(d.clone()),
            TraceEvent::Rng(d) => past = d.site.starts_with(site),
            TraceEvent::Msg(m) if past => msgs.push(m.clone()),
            TraceEvent::State { .. } if past => break,
            _ => {}
        }
    }
    (draws, msgs)
}

/// The answers to the prompts of the command at event `i`.
fn answers(t: &Trace, i: usize) -> Vec<String> {
    let cmds = t.events[i + 1..].iter().filter_map(|e| match e {
        TraceEvent::Cmd(c) => Some(c.clone()),
        _ => None,
    });
    cmds.take_while(|c| c.starts_with("yn "))
        .map(|c| c[3..].to_string())
        .collect()
}

/// The world C had when the command at event `i` was done: its state lines
/// up to the first `call`.
fn after_command(t: &Trace, i: usize) -> SimulationWorld {
    let mut l = Loader::new(t);
    for e in &t.events[..=i] {
        l.apply_event(e);
    }
    for e in &t.events[i + 1..] {
        if matches!(e, TraceEvent::State { tag, .. } if tag == "call") {
            break;
        }
        l.apply_event(e);
    }
    l.end_group();
    l.world
}

fn step(dir: &str) -> (i64, i64) {
    match dir {
        "h" => (-1, 0),
        "l" => (1, 0),
        "k" => (0, -1),
        "j" => (0, 1),
        "y" => (-1, -1),
        "u" => (1, -1),
        "b" => (-1, 1),
        _ => (1, 1),
    }
}

/// The first monster from the hero toward `dir`.
fn target(w: &SimulationWorld, dir: &str) -> ActorId {
    let (dx, dy) = step(dir);
    let h = w.hero_coord();
    (1..20)
        .find_map(|n| {
            let c = (h.x as i64 + dx * n, h.y as i64 + dy * n);
            w.actor_at(Coord::new_unchecked(c.0 as usize, c.1 as usize))
        })
        .expect("a monster in the line of the throw")
}

/// The fields a taming sets, of `mon` (C's `m_id`).
fn tamed_fields(w: &SimulationWorld, m_id: u32) -> Vec<(String, String)> {
    let f = mon_fields(w, mon_by_id(w, m_id).expect("the monster"));
    ["mtame", "mpeaceful", "malign", "edog"]
        .iter()
        .map(|k| {
            (
                k.to_string(),
                f.get(*k).map_or("-".into(), |v| v.to_string()),
            )
        })
        .collect()
}

/// Every throw of the `pet-*` traces that ends in `tamedog`: Rust's
/// `tamedog`, on C's world and draws, gives C's lines, draws and pet.
#[test]
fn every_tamedog_of_the_traces() {
    let mut calls = 0;
    for name in ["pet-tame"] {
        let t = oracle::load(name);
        for (i, mut w) in before_each_command(&t, "key t") {
            let (draws, msgs) = after_site(&t, i, "thitmonst ");
            let tames = msgs
                .iter()
                .any(|m| m.contains("amiable") || m.contains("catches"));
            if !tames {
                continue; // a miss: not tamedog
            }
            let ans = answers(&t, i);
            let letter = ans[0].chars().next().unwrap();
            let pack = w.arena.items_carried_by(w.player_id);
            let obj = *pack
                .iter()
                .find(|o| w.arena.items[**o].obj.invlet == letter)
                .expect("the thrown object");
            w.arena.items[obj].quantity = 1; // C threw one of the stack
            let mon = target(&w, &ans[1]);
            let m_id = w.arena.actors[mon].mon.m_id;
            w.attach_tape(draws.clone());
            let mut ev = Vec::new();
            assert!(w.tamedog(mon, Some(obj), true, &mut ev), "{name}: {i}");
            let taken = draws.len() - w.tape_left();
            assert!(draws[..taken]
                .iter()
                .all(|d| d.site.starts_with("obj_resists ")));
            assert!(draws[taken..]
                .iter()
                .all(|d| !d.site.starts_with("obj_resists ")));
            let rust: Vec<String> = pack_hero::lines(&ev);
            assert_eq!(rust, msgs, "{name}: command at {i}");
            let c = after_command(&t, i);
            assert_eq!(
                tamed_fields(&w, m_id),
                tamed_fields(&c, m_id),
                "{name}: {i}"
            );
            calls += 1;
        }
    }
    assert_eq!(calls, 2, "the kitten and the pony of pet-tame");
}

/// Every `makedog` of the `startup-pet-*` traces: on C's world at the step
/// `makedog` and with its draws, Rust makes C's pet.
#[test]
fn every_makedog_of_the_startup_traces() {
    let names = ["dog", "cat"]
        .iter()
        .flat_map(|p| (1..=3).map(move |n| format!("startup-pet-{p}-0{n}")));
    let mut made = 0;
    for name in names {
        let t = oracle::load(&name);
        let preferred = if name.contains("-dog-") {
            PetType::Dog
        } else {
            PetType::Cat
        };
        let mut l = Loader::new(&t);
        let (mut draws, mut phase) = (Vec::new(), 0);
        let mut before = None;
        for e in &t.events {
            if let TraceEvent::Step { name, .. } = e {
                phase = match name.as_str() {
                    "makedog" => 1,
                    "u_init_inventory_attrs" => 2,
                    "u_init_skills_discoveries" => 3,
                    _ => phase,
                };
            }
            if phase == 1 && before.is_none() && matches!(e, TraceEvent::Rng(_)) {
                l.end_group();
                before = Some(l.world.clone());
            }
            match e {
                TraceEvent::Rng(d) if phase == 1 => draws.push(d.clone()),
                _ if phase == 3 => break,
                _ => {
                    l.apply_event(e);
                }
            }
        }
        l.end_group();
        let mut w = before.expect("the world at makedog");
        // the header has the attributes of the end; C rolls them after
        // makedog (u_init_inventory_attrs), and ACURR is 3 before
        w.progress.attr_base = [3; 6];
        w.attach_tape(draws);
        let pet = w.makedog(preferred, &mut Vec::new()).expect("a pet");
        assert_eq!(w.tape_left(), 0, "{name}");
        let m_id = w.arena.actors[pet].mon.m_id;
        assert_eq!(w.startingpet_mid, m_id);
        let (rust, c) = (
            mon_fields(&w, pet),
            mon_fields(&l.world, mon_by_id(&l.world, m_id).unwrap()),
        );
        for key in [
            "species",
            "x",
            "y",
            "mhp",
            "mhpmax",
            "m_lev",
            "mtame",
            "mpeaceful",
            "malign",
            "edog",
            "female",
        ] {
            assert_eq!(rust.get(key), c.get(key), "{name}: {key}");
        }
        made += 1;
    }
    assert_eq!(made, 6);
}

// ---- a new game ----

fn new_game(role: RoleId, pettype: PetType) -> SimulationWorld {
    let config = CharacterConfig {
        name: "hero".into(),
        role,
        race: RaceId::Human,
        gender: Gender::Male,
        alignment: Alignment::Neutral,
        pettype,
    };
    SimulationWorld::new_with_character(7, config)
}

fn the_pet(w: &SimulationWorld) -> ActorId {
    mon_by_id(w, w.startingpet_mid).expect("the pet of the start")
}

// C: dog.c makedog, initedog
#[test]
fn a_new_game_has_its_pet_beside_the_hero() {
    let w = new_game(RoleId::Wizard, PetType::Any);
    let pet = the_pet(&w);
    let m = &w.arena.actors[pet];
    assert_eq!(w.ruleset.monster_for_actor(m).unwrap().id, Some(M::KITTEN));
    assert_eq!(m.coord.chebyshev_distance(w.hero_coord()), 1);
    assert_eq!((m.tameness, m.is_tame, m.is_peaceful), (10, true, true));
    let edog = m.mon.edog.as_ref().unwrap();
    // the attributes come after makedog (C u_init_inventory_attrs): ACURR is 3
    assert_eq!(
        (edog.apport, edog.dropdist, edog.hungrytime),
        (3, 10000, 1000)
    );
    assert_eq!((edog.ogoal.x, edog.ogoal.y), (-1, -1));
    assert!(w.minvent(pet).is_empty());
    // no pet: nothing is made, and no draw
    let none = new_game(RoleId::Wizard, PetType::None);
    assert_eq!(none.startingpet_mid, 0);
}

// C: dog.c makedog (dog.c:249)
#[test]
fn the_barbarians_dog_is_idefix() {
    let w = new_game(RoleId::Barbarian, PetType::Dog);
    let m = &w.arena.actors[the_pet(&w)];
    assert_eq!(
        w.ruleset.monster_for_actor(m).unwrap().id,
        Some(M::LITTLE_DOG)
    );
    assert_eq!(m.mon.mgivenname.as_deref(), Some("Idefix"));
    let cat = new_game(RoleId::Barbarian, PetType::Cat);
    assert_eq!(cat.arena.actors[the_pet(&cat)].mon.mgivenname, None);
}

// C: dog.c makedog, pet_type; role.c:209
#[test]
fn the_knights_pony_has_its_saddle() {
    let w = new_game(RoleId::Knight, PetType::Cat);
    let pony = the_pet(&w);
    let m = &w.arena.actors[pony];
    assert_eq!(w.ruleset.monster_for_actor(m).unwrap().id, Some(M::PONY));
    assert_ne!(m.mon.misc_worn_check & WornMask::W_SADDLE.bits(), 0);
    let saddle = w.minvent(pony);
    assert_eq!(saddle.len(), 1);
    assert_eq!(w.otyp(saddle[0]), Some(K::SADDLE));
}

// ---- taming ----

/// A hero in the room of `walk` with a tripe ration, and `species` three
/// squares east of her.
fn with_food(species: M, food: K) -> (SimulationWorld, ActorId, ItemId) {
    let mut w = room();
    w.set_locale(Locale::En);
    let mon = walk::spawn(&mut w, species, at(HERO.0 + 3, HERO.1));
    let m = &mut w.arena.actors[mon];
    m.speed = 0; // it stays where it is
    (m.is_tame, m.tameness) = (false, 0);
    let pid = w.player_id;
    let obj = new_object(&mut w, food, ItemLocation::CarriedBy(pid), Buc::Uncursed, 0);
    w.arena.items[obj].obj.invlet = 'e';
    (w, mon, obj)
}

fn throw_east(w: &mut SimulationWorld, obj: ItemId) -> Vec<String> {
    let throw = ActionAst::Throw {
        item: index(w, obj),
        count: None,
        shotlimit: None,
        dir: Some(Direction::East),
    };
    act(w, throw)
}

// C: dothrow.c thitmonst; dog.c tamedog, dog_eat
#[test]
fn a_thrown_treat_tames_a_dog() {
    let (mut w, dog, tripe) = with_food(M::LITTLE_DOG, K::TRIPE_RATION);
    let said = throw_east(&mut w, tripe);
    assert_eq!(
        said[..2],
        [
            "The little dog seems more amiable.",
            "Your little dog devours a tripe ration."
        ]
    );
    let m = &w.arena.actors[dog];
    assert!(m.tameness > 10 && m.is_tame && m.is_peaceful);
    assert!(m.mon.edog.is_some());
    assert!(!w.arena.items.contains_key(tripe), "the treat is eaten");
}

// C: dog.c tamedog (dog.c:1193-1219)
#[test]
fn a_tame_dog_catches_its_treat() {
    let (mut w, dog, tripe) = with_food(M::LITTLE_DOG, K::TRIPE_RATION);
    let mut ev = Vec::new();
    w.tamedog(dog, None, false, &mut ev);
    let tame = w.arena.actors[dog].tameness;
    let said = throw_east(&mut w, tripe);
    assert_eq!(said[0], "The little dog catches the tripe ration.");
    assert_eq!(said[1], "Your little dog eats a tripe ration.");
    assert_eq!(w.arena.actors[dog].tameness, tame + 1);
    // a full pet lets an apple fall
    let pack = ItemLocation::CarriedBy(w.player_id);
    let apple = new_object(&mut w, K::APPLE, pack, Buc::Uncursed, 0);
    w.arena.actors[dog].mon.meating = 0;
    let said = throw_east(&mut w, apple);
    assert!(said[0].starts_with("The apple misses"), "{said:?}");
}

// C: dog.c tamedog (dog.c:1240-1248)
#[test]
fn a_human_is_not_tamed_but_grows_peaceful() {
    let (mut w, nurse, _) = with_food(M::NURSE, K::TRIPE_RATION);
    w.arena.actors[nurse].is_fleeing = true;
    let mut ev = Vec::new();
    assert!(!w.tamedog(nurse, None, true, &mut ev));
    let m = &w.arena.actors[nurse];
    assert!(m.is_peaceful && !m.is_tame && !m.is_fleeing);
    assert_eq!(m.tameness, 0);
    assert_eq!(pack_hero::lines(&ev), ["The nurse seems more amiable."]);
}

// C: dog.c dogfood (dog.c:1001-1004)
#[test]
fn poison_is_not_food_unless_it_resists() {
    let (mut w, dog, tripe) = with_food(M::LITTLE_DOG, K::TRIPE_RATION);
    w.arena.items[tripe].poisoned = true;
    w.attach_tape(Vec::new()); // no draw
    assert_eq!(w.dogfood(dog, tripe), DogFood::Poison);
    // a soldier ant resists poison: obj_resists draws, and it is meat
    let (mut w, ant, tripe) = with_food(M::SOLDIER_ANT, K::TRIPE_RATION);
    w.arena.items[tripe].poisoned = true;
    w.attach_tape(vec![draw("rn2", 100, 50, "obj_resists zap.c:1469")]);
    assert_eq!(w.dogfood(ant, tripe), DogFood::Dogfood);
    assert_eq!(w.tape_left(), 0);
}

fn draw(func: &str, arg: i64, result: i64, site: &str) -> Draw {
    Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: site.into(),
    }
}

// ---- abuse, and the pet that comes back ----

fn tame_dog() -> (SimulationWorld, ActorId) {
    let (mut w, dog, _) = with_food(M::LITTLE_DOG, K::TRIPE_RATION);
    w.newedog(dog);
    w.initedog(dog, true);
    (w, dog)
}

// C: dog.c abuse_dog, wary_dog; sounds.c yelp, growl
#[test]
fn a_beaten_pet_turns_wild() {
    let (mut w, dog) = tame_dog();
    let mut ev = Vec::new();
    // tameness 10, 9, 8: rn2 of each is not 0, so it yelps
    w.attach_tape(vec![
        draw("rn2", 9, 3, "abuse_dog dog.c:1381"),
        draw("rn2", 8, 0, "abuse_dog dog.c:1381"),
        draw("rn2", 7, 5, "abuse_dog dog.c:1381"),
        draw("rn2", 4, 2, "wary_dog dog.c:1313"),
    ]);
    for _ in 0..3 {
        w.abuse_dog(dog, &mut ev);
    }
    assert_eq!(
        pack_hero::lines(&ev),
        [
            "The little dog yelps!",
            "The little dog growls!",
            "The little dog yelps!"
        ]
    );
    let edog = w.arena.actors[dog].mon.edog.clone().unwrap();
    assert_eq!((w.arena.actors[dog].tameness, edog.abuse), (7, 3));
    w.wary_dog(dog, true, &mut ev);
    let m = &w.arena.actors[dog];
    assert!(!m.is_tame && !m.is_peaceful, "rn2(abuse + 1) was not 0");
    assert_eq!(w.tape_left(), 0);
}

// C: dog.c wary_dog
#[test]
fn a_pet_its_master_killed_comes_back_hostile() {
    let (mut w, dog) = tame_dog();
    let edog = w.arena.actors[dog].mon.edog.as_mut().unwrap();
    (edog.killed_by_u, edog.abuse) = (true, 1);
    w.attach_tape(vec![draw("rn2", 2, 1, "wary_dog dog.c:1313")]);
    let mut ev = Vec::new();
    w.wary_dog(dog, true, &mut ev);
    let m = &w.arena.actors[dog];
    assert_eq!((m.tameness, m.is_tame, m.is_peaceful), (0, false, false));
    assert!(ev.is_empty(), "a pet that was dead comes back quietly");
    // one that was not abused keeps rn2(mtame + 1) of its tameness
    let (mut w, dog) = tame_dog();
    w.attach_tape(vec![draw("rn2", 11, 6, "wary_dog dog.c:1328")]);
    w.wary_dog(dog, true, &mut ev);
    let m = &w.arena.actors[dog];
    assert_eq!(m.tameness, 6);
    let edog = m.mon.edog.as_ref().unwrap();
    assert_eq!(
        (edog.revivals, edog.apport, edog.hungrytime),
        (1, 5, w.scheduler.turn as i64 + 500)
    );
}

// C: uhitm.c hmon_hitmon_pet: a pet the hero's blow hurts is abused (it
// yelps or growls before the blow's own line) and, still tame, flees for
// 10 * rnd(dmg) turns
#[test]
fn a_pet_the_hero_strikes_is_abused_and_flees() {
    let (mut w, dog) = tame_dog();
    let next_to = at(HERO.0 + 1, HERO.1);
    let m = &mut w.arena.actors[dog];
    (m.coord, m.hp, m.max_hp) = (next_to, 500, 500);
    w.progress.uhitinc = 10; // C u.uhitinc: her to-hit is more than any d20
    let said = act(&mut w, ActionAst::MeleeAttack(next_to));
    let hit = said.iter().position(|l| l.starts_with("You hit"));
    let hit = hit.expect("the blow lands in this world");
    let noise = ["The little dog yelps!", "The little dog growls!"];
    assert!(
        hit > 0 && noise.contains(&said[hit - 1].as_str()),
        "{said:?}"
    );
    let m = &w.arena.actors[dog];
    assert_eq!(m.tameness, 9, "{said:?}");
    // the turn that ends takes one off (mon.c:1205 m_calcdistress)
    assert!(m.is_fleeing && m.mon.mfleetim >= 9, "{said:?}");
}
