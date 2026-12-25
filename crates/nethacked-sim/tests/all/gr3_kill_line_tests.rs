//! Gate 3 review, GR3-7: the line of a kill. C `xkilled` (mon.c:3503) says
//! what the hero did, "it" for a monster she does not spot; C `monkilled`
//! (mon.c:3377) tells another monster's kill only where she sees it.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{props::intrinsic::FROMOUTSIDE, ItemKindId as K, Prop};
use nethacked_sim::{ActionAst, Buc, Coord, Direction, GameEvent, SimulationWorld, Tile};
use nethacked_types::Locale;

#[path = "support/pack_hero.rs"]
mod pack_hero;
use pack_hero::{act, carry_spe, hero, index, lines};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// A hostile `name` that stands still with one hit point, `far` squares east
/// of the hero.
fn prey(name: &str, far: usize) -> (SimulationWorld, ActorId) {
    let mut w = hero();
    let at = Coord::new_unchecked(10 + far, 5);
    let mon = w.spawn_monster_by_name(name, at).unwrap();
    let m = &mut w.arena.actors[mon];
    (m.is_peaceful, m.is_tame, m.speed, m.movement) = (false, false, 0, 0);
    (m.hp, m.ac, m.name) = (1, 10, name.into());
    (w, mon)
}

fn seen(_: &mut SimulationWorld) {}

fn dark(w: &mut SimulationWorld) {
    w.level.is_dark = true;
    w.level.lit = None; // no grid of light: the whole level is dark
}

fn blind(w: &mut SimulationWorld) {
    w.hero.afflictions.transient.blinded = 10;
}

fn blind_telepath(w: &mut SimulationWorld) {
    blind(w);
    w.set_intrinsic(Prop::Telepat, FROMOUTSIDE);
}

/// Throws a dagger that hits.
fn throw(w: &mut SimulationWorld, _: ActorId) -> Vec<String> {
    let dagger: ItemId = carry_spe(w, K::DAGGER, Buc::Uncursed, 0);
    w.attach_raw(vec![0]); // rnd(20) of the to-hit roll
    let item = index(w, dagger);
    let dir = Some(Direction::East);
    act(
        w,
        ActionAst::Throw {
            item,
            count: None,
            shotlimit: None,
            dir,
        },
    )
}

/// Zaps `kind` east.
fn zap(w: &mut SimulationWorld, kind: K) -> Vec<String> {
    let wand = carry_spe(w, kind, Buc::Uncursed, 4);
    let item_index = index(w, wand) as u32;
    act(
        w,
        ActionAst::ZapSelectedWand {
            item_index,
            expected_item: Some(wand),
            dir: Direction::East,
            energy: 6,
        },
    )
}

fn zap_missile(w: &mut SimulationWorld, _: ActorId) -> Vec<String> {
    zap(w, K::WAN_MAGIC_MISSILE)
}

fn zap_striking(w: &mut SimulationWorld, _: ActorId) -> Vec<String> {
    zap(w, K::WAN_STRIKING)
}

fn cast(w: &mut SimulationWorld, _: ActorId) -> Vec<String> {
    w.spells.spl_book = vec![nethacked_sim::spell::Spell {
        sp_id: nethacked_data::ItemKindId::SPE_MAGIC_MISSILE,
        sp_lev: 2,
        sp_know: 20_000,
    }];
    (w.player_pw, w.player_max_pw) = (50, 50);
    w.role_id = Some(nethacked_data::RoleId::Wizard); // whose spell it is
    w.progress.attr_base[1] = 18; // A_INT
    let you = w.player_id;
    w.arena.actors[you].level = 14;
    let dir = Direction::East;
    act(
        w,
        ActionAst::Cast {
            spell_index: 0,
            dir,
        },
    )
}

fn melee(w: &mut SimulationWorld, mon: ActorId) -> Vec<String> {
    let at = w.arena.actors[mon].coord;
    // overexertion's gethungry rn2(20) (eat.c:3191), then a sure to-hit
    w.attach_raw(vec![0, 0]);
    act(w, ActionAst::MeleeAttack(at))
}

/// How the hero sees or senses a monster two squares away.
type Sight = fn(&mut SimulationWorld);
/// How she kills it.
type Kill = fn(&mut SimulationWorld, ActorId) -> Vec<String>;

fn told(said: &[String], want: &str) {
    let kills = |l: &&String| {
        let blow = l.contains("hits the gray unicorn") || l.ends_with("resists!");
        let named = l.contains("unicorn") && !blow;
        named || l.contains("kill") || l.contains("slain") || l.contains("destroy")
    };
    let got: Vec<&String> = said.iter().filter(kills).collect();
    assert_eq!(got, [want], "{said:?}");
}

// C: mon.c xkilled:3503
#[test]
fn a_kill_tells_no_name_of_what_she_does_not_spot() {
    let named = "You kill the gray unicorn!";
    let sights: [(Sight, &str); 4] = [
        (seen, named),
        (dark, "You kill it!"),
        (blind, "You kill it!"),
        (blind_telepath, named),
    ];
    let kills: [Kill; 4] = [throw, zap_missile, zap_striking, cast];
    for kill in kills {
        for (sight, want) in sights {
            let (mut w, mon) = prey("gray unicorn", 2);
            sight(&mut w);
            told(&kill(&mut w, mon), want);
            assert!(w.arena.actors.get(mon).is_none_or(|m| m.is_dead));
        }
    }
}

// C: mon.c xkilled:3503
#[test]
fn a_blind_hero_kills_it_hand_to_hand() {
    for (sight, want) in [
        (seen as Sight, "You kill the gray unicorn!"),
        (blind, "You kill it!"),
    ] {
        let (mut w, mon) = prey("gray unicorn", 1);
        // a stream where the blow hits: C's
        // rndencode draw (allmain.c:72) moved the old one
        w.rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(1);
        // C's `find_mac` reads the species' armor class (2), not the record's
        // 10 (F1): luck makes the blow a sure hit
        w.player_luck = 13;
        sight(&mut w);
        let said = melee(&mut w, mon);
        assert!(said.iter().any(|l| l == want), "{want} {said:?}");
        assert!(!said.iter().any(|l| l.contains("is killed")), "{said:?}");
        // F78: the blow that kills says only the kill (uhitm.c
        // hmon_hitmon_msg_hit, `!hmd->destroyed`)
        assert!(!said.iter().any(|l| l.starts_with("You hit")), "{said:?}");
    }
}

// C: mondata.h nonliving:218
#[test]
fn what_never_lived_is_destroyed() {
    for (name, want) in [
        ("jackal", "You kill the jackal!"),
        ("imp", "You kill the imp!"),
        ("kobold zombie", "You destroy the kobold zombie!"),
        ("gnome mummy", "You destroy the gnome mummy!"),
        ("vampire lord", "You destroy the vampire lord!"),
        ("ghoul", "You destroy the ghoul!"),
        ("manes", "You destroy the manes!"),
        ("straw golem", "You destroy the straw golem!"),
        ("fog cloud", "You destroy the fog cloud!"),
        ("Medusa", "You kill Medusa!"),
    ] {
        let kills: [Kill; 2] = [throw, |w, _| zap(w, K::WAN_FIRE)];
        for kill in kills {
            let (mut w, mon) = prey(name, 2);
            let said = kill(&mut w, mon);
            assert!(said.iter().any(|l| l == want), "{want} {said:?}");
        }
    }
    let (mut w, mon) = prey("kobold zombie", 2);
    blind(&mut w);
    assert!(throw(&mut w, mon).iter().any(|l| l == "You destroy it!"));
}

// C: mon.c xkilled:3508, x_monnam with "poor"
#[test]
fn her_own_pet_is_poor() {
    for (sight, want) in [
        (seen as Sight, "You kill the poor little dog!"),
        (dark, "You kill it!"),
    ] {
        let (mut w, mon) = prey("little dog", 2);
        w.arena.actors[mon].is_tame = true;
        w.arena.actors[mon].is_peaceful = true;
        sight(&mut w);
        let said = zap_missile(&mut w, mon);
        assert!(said.iter().any(|l| l == want), "{want} {said:?}");
    }
}

// C: do_name.c:943 x_monnam: "saddled " only `!Blind && !Hallucination`
#[test]
fn a_blind_hero_does_not_see_the_saddle_she_kills() {
    for (sight, want) in [
        (seen as Sight, "You kill the saddled pony!"),
        (blind_telepath, "You kill the pony!"),
    ] {
        let (mut w, mon) = prey("pony", 2);
        w.arena.actors[mon].mon.misc_worn_check = nethacked_data::WornMask::W_SADDLE.bits();
        sight(&mut w);
        let said = zap_missile(&mut w, mon);
        assert!(said.iter().any(|l| l == want), "{want} {said:?}");
    }
}

#[test]
fn the_line_of_a_kill_in_ukrainian() {
    for (name, sight, want) in [
        ("jackal", seen as Sight, "Ви вбиваєте: шакал!"),
        ("jackal", blind, "Ви вбиваєте: щось!"),
        ("skeleton", seen, "Ви знищуєте: скелет!"),
    ] {
        let (mut w, mon) = prey(name, 2);
        w.set_locale(Locale::Uk);
        sight(&mut w);
        let said = throw(&mut w, mon);
        assert!(said.iter().any(|l| l == want), "{want} {said:?}");
    }
}

/// What she is told when one monster kills `name`, `far` squares from her.
fn killed_by_another(name: &str, sight: Sight, far: usize, tame: bool) -> Vec<String> {
    let (mut w, mon) = prey(name, far);
    let at = Coord::new_unchecked(10 + far, 6);
    w.level.set_tile(at, Tile::Room);
    let killer = w.spawn_monster_by_name("jackal", at).unwrap();
    (w.arena.actors[mon].is_tame, w.arena.actors[mon].is_dead) = (tame, true);
    sight(&mut w);
    let mut events: Vec<GameEvent> = Vec::new();
    w.on_actor_killed(killer, mon, &mut events);
    lines(&events)
}

// C: mon.c monkilled:3384, mondead:3101
#[test]
fn another_monsters_kill_is_told_where_she_sees_it() {
    let told = |name, sight, tame| killed_by_another(name, sight, 2, tame);
    assert_eq!(told("newt", seen, false), ["The newt is killed!"]);
    assert_eq!(told("Medusa", seen, false), ["Medusa is killed!"]);
    let golem = ["The straw golem is destroyed!"];
    assert_eq!(told("straw golem", seen, false), golem);
    assert!(told("newt", dark, false).is_empty());
    // she senses its mind, but does not see the square
    assert!(told("gnome", blind_telepath, false).is_empty());
    let sad = "You have a sad feeling for a moment, then it passes.";
    assert_eq!(told("little dog", dark, true), [sad]);
    assert_eq!(
        told("little dog", seen, true),
        ["The little dog is killed!"]
    );
}
