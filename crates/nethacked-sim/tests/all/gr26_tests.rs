//! Card Q1 of M6c: the repairs of the review of its first wave (GR26).

use nethacked_data::mondata::{always_hostile, always_peaceful};
use nethacked_data::{
    CharacterConfig, ItemKindId as K, MonsterSound, MonsterSpeciesId as M, Prop, RoleId,
};
use nethacked_sim::{ActionAst, EndHow, GameEvent, Killer, Ruleset, SimulationWorld, WornMask};
use nethacked_types::{Alignment, Coord, Direction, DoorState, MountState, Tile};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/made.rs"]
mod support_made;
#[path = "support/turn.rs"]
mod turn;
#[path = "support/walk.rs"]
mod walk;

use walk::{at, give, grant, put_hero, room, spawn, HERO};

const HERE: Coord = Coord::new_unchecked(HERO.0, HERO.1);

fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    let text = |e: GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text),
        _ => None,
    };
    let events = w.step_player_action(action);
    events.into_iter().filter_map(text).collect()
}

/// A quiet room, a hero of 500 points, and the seed.
fn quiet(seed: u64) -> SimulationWorld {
    let mut w = room();
    turn::quiet(&mut w);
    w.rng = ChaCha8Rng::seed_from_u64(seed);
    let hero = &mut w.arena.actors[w.player_id];
    (hero.hp, hero.max_hp, hero.level) = (500, 500, 30);
    w
}

/// GR26-2. The chasm opens under the rider, not under the steed, which is on no square.
// C: music.c do_earthquake, do_pit: m_at
#[test]
fn a_chasm_takes_the_rider_not_the_steed() {
    let mut fell = 0;
    for seed in 0..40 {
        let mut w = quiet(seed);
        let pony = spawn(&mut w, M::PONY, HERE);
        let steed = &mut w.arena.actors[pony];
        (steed.is_tame, steed.is_peaceful) = (true, true);
        (steed.hp, steed.max_hp) = (100, 100);
        w.hero.mount = Some(MountState {
            steed_id: pony,
            saddle_equipped: true,
        });
        let pid = w.player_id;
        let drum = give(&mut w, pid, K::DRUM_OF_EARTHQUAKE);
        w.arena.items[drum].enchantment = 3;
        let said = act(&mut w, ActionAst::Apply(0));
        fell += usize::from(said.iter().any(|l| l == "You fall into a chasm!"));
        let steeds = |l: &&String| l.contains("pony") && l.contains("chasm");
        assert_eq!(said.iter().find(steeds), None);
    }
    assert!(fell > 0);
}

/// GR26-3. One who lives on where the broken bridge was goes north, for the square has lost the
/// direction of its bridge.
// C: dbridge.c do_entity, get_wall_for_db
#[test]
fn a_hero_saved_under_the_broken_bridge_goes_north() {
    let span = HERE;
    let gate = span.step(Direction::East).unwrap();
    let north = span.step(Direction::North).unwrap();
    let mut went = 0;
    for seed in 0..60 {
        let mut w = quiet(seed);
        let state = DoorState::NoDoor;
        let trapped = false;
        w.level.set_tile(span, Tile::drawbridge_of(true, 2)); // DB_EAST
        w.level.set_tile(gate, Tile::Door { state, trapped });
        grant(&mut w, Prop::Levitation);
        let pid = w.player_id;
        w.arena.actors[pid].hp = 1;
        let wand = give(&mut w, pid, K::WAN_STRIKING);
        w.arena.items[wand].enchantment = 4;
        let amulet = give(&mut w, pid, K::AMULET_OF_LIFE_SAVING);
        w.setworn(Some(amulet), WornMask::W_AMUL);
        let item_index = w.invent().iter().position(|i| *i == wand).unwrap() as u32;
        let said = act(
            &mut w,
            ActionAst::ZapSelectedWand {
                item_index,
                expected_item: Some(wand),
                dir: Direction::Down,
                energy: 6,
            },
        );
        assert_eq!(*w.level.get_tile(span), Tile::Moat, "{said:?}");
        let saved = said.iter().any(|l| l.contains("medallion crumbles"));
        let now = w.hero_coord();
        assert!(now == span || (saved && now == north), "{now:?} {said:?}");
        went += usize::from(now == north);
    }
    assert!(went > 0);
}

/// GR26-4. A confused hero gets no farther than its first line.
// C: spell.c study_book, confused_book
#[test]
fn a_confused_hero_does_not_open_the_book_of_the_dead() {
    let mut w = quiet(1);
    let pid = w.player_id;
    give(&mut w, pid, K::SPE_BOOK_OF_THE_DEAD);
    w.hero.afflictions.transient.confused = 10;
    let turn = w.scheduler.turn;
    let said = act(&mut w, ActionAst::Read(0));
    let line = "You find yourself reading the first line over and over again.";
    assert_eq!(said, [line]);
    assert!(w.scheduler.turn > turn && !w.oc_name_known(K::SPE_BOOK_OF_THE_DEAD));
}

/// GR26-5. Only the god she began with doubles the score, not the one of a helm.
// C: end.c really_done
#[test]
fn an_ascension_to_another_god_doubles_nothing() {
    let score = |helm: bool| {
        let mut w = quiet(1);
        w.arena.actors[w.player_id].alignment = Alignment::Lawful;
        w.gods.ualignbase = [Alignment::Lawful; 2];
        let pid = w.player_id;
        give(&mut w, pid, K::HELM_OF_OPPOSITE_ALIGNMENT);
        if helm {
            act(&mut w, ActionAst::Wear(0));
            let now = w.arena.actors[pid].alignment;
            assert_eq!(now, Alignment::Chaotic);
        }
        w.progress.urexp = 1000;
        w.end_game(EndHow::Ascended, Killer::default());
        w.game_end().expect("ended").score
    };
    assert_eq!(score(false), 2 * score(true));
}

/// GR26-7. Each square comes into her view as it changes, though she is blind.
// C: mklev.c mkinvpos
#[test]
fn a_blind_hero_sees_what_the_opening_ground_takes() {
    let mut w = quiet(1);
    support_made::stand_at_invocation(&mut w);
    w.vibrating_square = Some(HERE);
    put_hero(&mut w, HERE);
    let pid = w.player_id;
    let [holder, bell, book] = [
        K::CANDELABRUM_OF_INVOCATION,
        K::BELL_OF_OPENING,
        K::SPE_BOOK_OF_THE_DEAD,
    ]
    .map(|kind| give(&mut w, pid, kind));
    let item = &mut w.arena.items[holder];
    (item.enchantment, item.obj.age, item.obj.lamplit) = (7, 400, true);
    w.arena.items[bell].enchantment = 3;
    w.arena.items[bell].obj.age = w.scheduler.turn as i64;
    w.hero.afflictions.transient.blinded = 50;
    let gnome = spawn(&mut w, M::GNOME, at(HERO.0 + 4, HERO.1)); // in the moat of the fourth ring
    let index = w.invent().iter().position(|i| *i == book).unwrap();
    let said = act(&mut w, ActionAst::Read(index));
    assert!(!w.arena.actors.contains_key(gnome), "{said:?}");
    assert!(said.iter().any(|l| l == "You drown the gnome."), "{said:?}");
}

/// GR26-9. Her role makes the species of her quest its own, in her world only, and a load again.
// C: role.c role_init; restore.c restgamestate
#[test]
fn a_role_changes_her_quest_and_a_loaded_game_has_it_too() {
    let config = |role, alignment| CharacterConfig {
        role,
        alignment,
        ..Default::default()
    };
    let w = one_hero::with(1, config(RoleId::Tourist, Alignment::Neutral));
    let rogue = one_hero::with(1, config(RoleId::Rogue, Alignment::Chaotic));
    let saved = rogue.to_save_json().unwrap();
    let rules = Ruleset::vanilla();
    let loaded = SimulationWorld::from_save_json(&saved, rules, &rogue.ruleset_ref).unwrap();
    let of = |w: &SimulationWorld, name: &str| w.ruleset.monster(name).unwrap().clone();
    let thief = of(&w, "Master of Thieves");
    assert_eq!(thief.msound, MonsterSound::Nemesis);
    assert!(always_hostile(&thief) && thief.always_hostile && !always_peaceful(&thief));
    assert!(thief.has_flag("wantsarti") && !thief.has_flag("close"));
    for w in [&rogue, &loaded] {
        let thief = of(w, "Master of Thieves");
        assert_eq!((thief.msound, thief.maligntyp), (MonsterSound::Leader, -3));
        assert!(always_peaceful(&thief) && thief.has_flag("close"));
        assert_eq!(of(w, "thug").maligntyp, -3);
    }
    assert_eq!(rogue.ruleset, loaded.ruleset);
}
