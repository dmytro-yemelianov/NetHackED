//! M5a A1: what `;` says of a monster (pager.c `look_at_monster`, `lookat`)
//! and the refusals of naming one (do_name.c `do_mgivenname`).

use nethacked_arena::ActorId;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{create_monster_record, MonsterSpeciesId as Pm, Prop};
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::{Coord, Locale, Tile, TrapRecord, TrapType, COLNO, ROWNO};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// A lit level of floor with the hero alone at (5, 5).
fn hall() -> SimulationWorld {
    let config = nethacked_data::CharacterConfig {
        pettype: nethacked_data::PetType::None,
        ..Default::default()
    };
    let mut w = one_hero::with(11, config);
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    w.level.lit = Some(vec![vec![true; ROWNO]; COLNO]);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.arena.items.retain(|_, _| false);
    w.arena.actors[pid].coord = at(5, 5);
    w
}

fn spawn(w: &mut SimulationWorld, species: Pm, c: Coord) -> ActorId {
    let rec = create_monster_record(species, c, &mut w.rng.clone());
    w.arena.spawn_actor(rec)
}

fn look(w: &mut SimulationWorld, c: Coord) -> (String, String) {
    w.lookat_creature(c).expect("a creature's square")
}

fn said(text: &str) -> (String, String) {
    (text.into(), String::new())
}

/// pager.c:433-475.
#[test]
fn farlook_tells_a_tame_monster() {
    let mut w = hall();
    let kitten = spawn(&mut w, Pm::KITTEN, at(6, 5));
    w.arena.actors[kitten].is_tame = true;
    w.arena.actors[kitten].tameness = 10;
    assert_eq!(look(&mut w, at(6, 5)), said("tame kitten"));
    w.locale = Locale::Uk;
    let uk = look(&mut w, at(6, 5)).0;
    assert!(uk.ends_with("(ручна істота)"), "{uk}");
    w.locale = Locale::En;
    let gnome = spawn(&mut w, Pm::GNOME, at(8, 5));
    w.arena.actors[gnome].is_peaceful = true;
    w.arena.actors[gnome].mon.msleeping = true;
    assert_eq!(look(&mut w, at(8, 5)), said("peaceful gnome, asleep"));
    let jackal = spawn(&mut w, Pm::JACKAL, at(5, 8));
    w.arena.actors[jackal].mon.mfrozen = 3;
    let frozen = "jackal, can't move (paralyzed or sleeping or busy)";
    assert_eq!(look(&mut w, at(5, 8)), said(frozen));
    // she learns the web that holds the orc
    let orc = spawn(&mut w, Pm::HILL_ORC, at(3, 3));
    w.arena.actors[orc].mon.mtrapped = true;
    let web = TrapRecord::new(TrapType::Web, at(3, 3));
    w.level.traps.insert(at(3, 3), web);
    assert_eq!(look(&mut w, at(3, 3)), said("hill orc, trapped in a web"));
    assert!(w.level.traps[&at(3, 3)].tseen);
    let trap = TrapRecord::new(TrapType::BearTrap, at(3, 3));
    w.level.traps.insert(at(3, 3), trap);
    let held = said("hill orc, trapped in a bear trap");
    assert_eq!(look(&mut w, at(3, 3)), held);
    // pager.c:703-707: every square around a hero who is swallowed
    let vortex = spawn(&mut w, Pm::ICE_VORTEX, at(5, 5));
    w.plight.ustuck = Some(vortex);
    w.plight.uswallow = true;
    assert_eq!(look(&mut w, at(6, 6)), said("interior of the ice vortex"));
}

/// pager.c:485-552, 1618-1620.
#[test]
fn farlook_tells_how_the_hero_sees_it() {
    let mut w = hall();
    let orc = spawn(&mut w, Pm::HILL_ORC, at(7, 5));
    // by normal vision alone: nothing
    assert_eq!(look(&mut w, at(7, 5)).1, "");
    w.arena.actors[orc].mon.minvis = true;
    w.set_intrinsic(Prop::SeeInvis, FROMOUTSIDE);
    let seen = ("invisible hill orc".into(), "see invisible".into());
    assert_eq!(look(&mut w, at(7, 5)), seen);
    w.arena.actors[orc].mon.minvis = false;
    w.set_intrinsic(Prop::DetectMonsters, FROMOUTSIDE);
    assert_eq!(look(&mut w, at(7, 5)).1, "normal vision, monster detection");
    w.locale = Locale::Uk;
    let uk = look(&mut w, at(7, 5)).1;
    assert_eq!(uk, "звичайний зір, виявлення монстрів");
    w.locale = Locale::En;
    let mut w = hall();
    spawn(&mut w, Pm::HILL_ORC, at(7, 5));
    w.set_intrinsic(Prop::Blinded, FROMOUTSIDE);
    w.set_intrinsic(Prop::Telepat, FROMOUTSIDE);
    assert_eq!(
        look(&mut w, at(7, 5)),
        ("hill orc".into(), "telepathy".into())
    );
}

/// pager.c:63, 720-727: the mark `I` and a warning.
#[test]
fn farlook_on_the_mark_of_an_unseen_monster() {
    let mut w = hall();
    w.level.remembered_unseen.insert(at(9, 5));
    assert_eq!(look(&mut w, at(9, 5)), said("remembered, unseen, creature"));
    w.locale = Locale::Uk;
    let uk = "запам'ятована, невидима, істота";
    assert_eq!(look(&mut w, at(9, 5)), said(uk));
    w.locale = Locale::En;
    // a floor square is not the engine's to name
    assert_eq!(w.lookat_creature(at(9, 9)), None);
    w.set_intrinsic(Prop::Blinded, FROMOUTSIDE);
    w.set_intrinsic(Prop::Warning, FROMOUTSIDE);
    let troll = spawn(&mut w, Pm::TROLL, at(5, 9));
    w.arena.actors[troll].level = 8; // m_lev / 4 = 2 (display.c warning_of)
    let anxiety = "unknown creature causing you anxiety";
    assert_eq!(look(&mut w, at(5, 9)), said(anxiety));
}

/// do_name.c:213, 250, 265-267, 525.
#[test]
fn naming_a_unique_monster_is_refused() {
    let mut w = hall();
    let medusa = spawn(&mut w, Pm::MEDUSA, at(8, 5));
    let question = "What do you want to call Medusa?";
    assert_eq!(w.mgivenname_prompt(at(8, 5)).as_deref(), Some(question));
    let mut events = Vec::new();
    w.do_mgivenname(at(8, 5), "Snakes", &mut events);
    let lines: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(lines, ["Medusa doesn't like being called names!"]);
    assert_eq!(w.arena.actors[medusa].mon.mgivenname, None);
    let en = Locale::En;
    assert_eq!(nethacked_i18n::Messages::name_a_monster(en), "a monster");
    let goal = "Move cursor to the monster you want to name:";
    assert_eq!(nethacked_i18n::Messages::move_cursor_to_monster(en), goal);
}
