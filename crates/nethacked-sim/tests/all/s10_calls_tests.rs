//! S10: the calls of `breathwep_name`, `flash_str` and `mind_blast` that
//! their ports did not make (C mthrowu.c, zap.c, monmove.c).

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_data::attack_tables::HALLUBLASTS;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};

use walk::{room, spawn};

fn lines(events: &[GameEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// A hallucinating hero; a red dragon four squares east breathes at her.
/// What was said on the turn of the breath.
fn hallucinated_breath() -> Vec<String> {
    let mut w = room();
    w.vision_recalc();
    let pid = w.player_id;
    let here = w.hero_coord();
    let dragon = spawn(&mut w, M::RED_DRAGON, walk::at(here.x + 4, here.y));
    for _ in 0..300 {
        w.hero.afflictions.transient.hallucinating = 1000;
        w.arena.actors[pid].hp = w.arena.actors[pid].max_hp.max(500);
        w.arena.actors[pid].max_hp = w.arena.actors[pid].hp;
        w.arena.actors[dragon].coord = walk::at(here.x + 4, here.y);
        w.arena.actors[dragon].mspec_used = 0;
        let said = lines(&w.step_menu_requested(ActionAst::Wait));
        if said.iter().any(|l| l.contains(" breathes ")) {
            return said;
        }
    }
    panic!("the dragon never breathed");
}

// C: mthrowu.c:1085-1086 breathwep_name: `if (Hallucination) return
// rnd_hallublast()`, in "%s breathes %s!" (mthrowu.c:1120)
#[test]
fn a_hallucinating_hero_sees_a_silly_breath() {
    let said = hallucinated_breath();
    let line = said.iter().find(|l| l.contains(" breathes ")).unwrap();
    let breath = line.split(" breathes ").nth(1).unwrap();
    let breath = breath.strip_suffix('!').unwrap();
    assert!(HALLUBLASTS.contains(&breath), "{line}");
}

// C: zap.c:6436-6440 flash_str: `Sprintf(fltxt, "blast of %s",
// rnd_hallublast())`, in dobuzz's "%s hits you!" or "%s whizzes by you!"
// (zap.c:4964, 4984)
#[test]
fn a_hallucinating_hero_sees_a_blast_of_something() {
    let said = hallucinated_breath();
    let thing = said.iter().find_map(|l| {
        let rest = l.strip_prefix("The blast of ")?;
        rest.strip_suffix(" hits you!")
            .or_else(|| rest.strip_suffix(" whizzes by you!"))
    });
    let thing = thing.unwrap_or_else(|| panic!("no blast line: {said:?}"));
    assert!(HALLUBLASTS.contains(&thing), "{said:?}");
}

/// A hostile mind flayer five squares east of the hero and a peaceful
/// newt with one hit point next to it, until the blast kills the newt.
fn blasted_newt() -> (SimulationWorld, Vec<String>) {
    let mut w = room();
    w.vision_recalc();
    let pid = w.player_id;
    let here = w.hero_coord();
    let flayer = spawn(&mut w, M::MIND_FLAYER, walk::at(here.x + 5, here.y));
    let newt = spawn(&mut w, M::NEWT, walk::at(here.x + 5, here.y + 2));
    w.arena.actors[newt].is_peaceful = true;
    for _ in 0..3000 {
        w.arena.actors[pid].hp = w.arena.actors[pid].max_hp.max(500);
        w.arena.actors[pid].max_hp = w.arena.actors[pid].hp;
        w.arena.actors[flayer].coord = walk::at(here.x + 5, here.y);
        w.arena.actors[newt].coord = walk::at(here.x + 5, here.y + 2);
        w.arena.actors[newt].hp = 1;
        let said = lines(&w.step_menu_requested(ActionAst::Wait));
        if w.arena.actors.get(newt).is_none_or(|m| m.hp == 0) {
            return (w, said);
        }
    }
    panic!("the blast never killed the newt");
}

// C: monmove.c:640-642 mind_blast: `if (DEADMONSTER(m2)) monkilled(m2, "",
// AD_DRIN)`; mon.c:3386 monkilled: "%s is %s%s%s!" with no " by the "
#[test]
fn a_mind_blast_kills_a_monster_of_the_other_side_with_its_line() {
    let (_, said) = blasted_newt();
    let at = said.iter().position(|l| l == "It locks on to the newt.");
    let at = at.unwrap_or_else(|| panic!("{said:?}"));
    assert_eq!(said[at + 1], "The newt is killed!", "{said:?}");
}

/// A hill orc three squares east of the hero throws its tethered aklys for
/// `turns` turns; how many times it threw, and how many times it was told
/// that the aklys came back to its hand. One throw in a hundred loses the aklys
/// (mthrowu.c:858), so `turns` is small.
fn aklys_volleys(
    w: &mut SimulationWorld,
    orc: nethacked_arena::ActorId,
    turns: u32,
) -> (usize, usize) {
    let pid = w.player_id;
    let here = w.hero_coord();
    let (mut thrown, mut told) = (0, 0);
    for _ in 0..turns {
        w.arena.actors[pid].hp = w.arena.actors[pid].max_hp.max(500);
        w.arena.actors[pid].max_hp = w.arena.actors[pid].hp;
        w.arena.actors[orc].coord = walk::at(here.x + 3, here.y);
        let said = lines(&w.step_menu_requested(ActionAst::Wait));
        thrown += said
            .iter()
            .filter(|l| l.starts_with("The hill orc throws "))
            .count();
        told += said
            .iter()
            .filter(|l| l.ends_with("returns to the hill orc's hand!"))
            .count();
    }
    (thrown, told)
}

// C: mthrowu.c:883-889 return_from_mtoss: `static long do_not_annoy`; the
// line is said when it is 0 or more than 500 moves old
#[test]
fn a_returning_aklys_is_told_once_in_five_hundred_moves() {
    use nethacked_data::{ItemKindId as K, WornMask};
    use nethacked_types::Tile;
    let mut w = room();
    w.rng = rand::SeedableRng::seed_from_u64(10);
    w.vision_recalc();
    let here = w.hero_coord();
    // a corridor: the orc stays lined up with the hero
    for x in here.x - 1..=here.x + 4 {
        w.level.set_tile(walk::at(x, here.y - 1), Tile::Stone);
        w.level.set_tile(walk::at(x, here.y + 1), Tile::Stone);
    }
    let orc = spawn(&mut w, M::HILL_ORC, walk::at(here.x + 3, here.y));
    let aklys = walk::give(&mut w, orc, K::AKLYS);
    w.arena.actors[orc].mon.mw = Some(aklys);
    w.arena.items[aklys].obj.owornmask = WornMask::W_WEP.bits();
    let (thrown, told) = aklys_volleys(&mut w, orc, 20);
    assert!(thrown >= 3, "it threw {thrown} times");
    assert_eq!(told, 1);
    // 501 moves after the line it is said again
    w.scheduler.turn += 501;
    let (_, told) = aklys_volleys(&mut w, orc, 20);
    assert_eq!(told, 1);
}

// C: mthrowu.c:883 `static long do_not_annoy` is not in the save: a restore
// runs in a new process (save.c:56-65 ends with nh_terminate), where it is 0
#[test]
fn a_restore_forgets_when_the_aklys_line_was_said() {
    use nethacked_data::{ItemKindId as K, WornMask};
    use nethacked_types::Tile;
    let mut w = room();
    w.rng = rand::SeedableRng::seed_from_u64(10);
    w.vision_recalc();
    let here = w.hero_coord();
    for x in here.x - 1..=here.x + 4 {
        w.level.set_tile(walk::at(x, here.y - 1), Tile::Stone);
        w.level.set_tile(walk::at(x, here.y + 1), Tile::Stone);
    }
    let orc = spawn(&mut w, M::HILL_ORC, walk::at(here.x + 3, here.y));
    let aklys = walk::give(&mut w, orc, K::AKLYS);
    w.arena.actors[orc].mon.mw = Some(aklys);
    w.arena.items[aklys].obj.owornmask = WornMask::W_WEP.bits();
    let (_, told) = aklys_volleys(&mut w, orc, 20);
    assert_eq!(told, 1);
    assert_ne!(w.attack.do_not_annoy, 0);
    let json = w.to_save_json().unwrap();
    let mut w = SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    assert_eq!(w.attack.do_not_annoy, 0);
    // within 500 moves of the last line, yet said again after the restore
    let (_, told) = aklys_volleys(&mut w, orc, 20);
    assert_eq!(told, 1);
}
