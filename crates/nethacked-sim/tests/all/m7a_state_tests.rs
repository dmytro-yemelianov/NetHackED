//! M7a X2: the hero's state in C's fields, from a new game through a save.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

use nethacked_core::{ActionAst, Reply};
use nethacked_data::{ItemKindId, RoleId, Ruleset};
use nethacked_sim::spell::{SpellKnowledge, KEEN};
use nethacked_sim::{CharacterConfig, ObjectTimerKind, ObjectTimerTarget, SimulationWorld};

fn wizard() -> SimulationWorld {
    let config = CharacterConfig {
        role: RoleId::Wizard,
        ..Default::default()
    };
    one_hero::with(1, config)
}

fn loaded(w: &SimulationWorld) -> SimulationWorld {
    let saved = w.to_save_json().expect("save");
    SimulationWorld::from_save_json(&saved, Ruleset::vanilla(), &w.ruleset_ref).expect("load")
}

/// C u_init_misc: no prayers just yet; initialspell: every book of the kit is
/// remembered for `KEEN` turns. Both outlive a save.
// C: u_init.c u_init_misc; spell.c initialspell
#[test]
fn a_new_wizard_knows_the_books_of_her_kit_and_the_gods_wait() {
    let w = wizard();
    assert_eq!(w.gods.ublesscnt, 300);
    let book = &w.spells.spl_book;
    assert!(book.len() >= 2, "force bolt and another: {book:?}");
    assert_eq!(book[0].sp_id, ItemKindId::SPE_FORCE_BOLT);
    assert!(book.iter().all(|s| s.sp_know == KEEN));
    let again = loaded(&w);
    assert_eq!(again.spells, w.spells);
    assert_eq!(again.gods, w.gods);
}

/// C known_spell: fresh above a tenth of `KEEN`, going stale to 0, forgotten.
// C: spell.c:2363 known_spell
#[test]
fn a_spell_goes_stale_and_is_forgotten() {
    let mut w = wizard();
    let bolt = ItemKindId::SPE_FORCE_BOLT;
    let state = |know: i32, w: &mut SimulationWorld| {
        w.spells.spl_book[0].sp_know = know;
        w.known_spell(bolt)
    };
    assert_eq!(state(KEEN / 10 + 1, &mut w), SpellKnowledge::Fresh);
    assert_eq!(state(KEEN / 10, &mut w), SpellKnowledge::GoingStale);
    assert_eq!(state(0, &mut w), SpellKnowledge::Forgotten);
    let unread = ItemKindId::SPE_FINGER_OF_DEATH;
    assert_eq!(w.known_spell(unread), SpellKnowledge::Unknown);
}

/// C cleanup_burn: a stopped burn timer puts the light out and gives the lamp
/// back the fuel it did not use.
// C: timeout.c cleanup_burn
#[test]
fn stopping_a_burn_timer_puts_the_light_out() {
    let mut w = wizard();
    let lamp = *w.invent().first().expect("a kit");
    let item = &mut w.arena.items[lamp];
    (item.obj.age, item.obj.lamplit) = (100, true);
    let on = ObjectTimerTarget::Active(lamp);
    let kind = ObjectTimerKind::BurnObject;
    w.start_object_timer(on, kind, 40).expect("starts");
    assert_eq!(w.stop_object_timer(on, kind), Some(40));
    let item = &w.arena.items[lamp].obj;
    assert_eq!((item.age, item.lamplit), (140, false));
}

/// C `Punished` is `uball != 0`: the ball is a worn slot and outlives a save.
// C: youprop.h Punished; worn.c setworn
#[test]
fn a_hero_wearing_a_ball_is_punished() {
    let mut w = wizard();
    assert!(!w.punished());
    let ball = w.arena.spawn_item(nethacked_data::create_item_record(
        ItemKindId::HEAVY_IRON_BALL,
        nethacked_arena::ItemLocation::CarriedBy(w.player_id),
        nethacked_types::Buc::Uncursed,
    ));
    w.setworn(Some(ball), nethacked_sim::WornMask::W_BALL);
    assert!(loaded(&w).punished());
}

/// C `make_engr_at`: blood is its own kind, and the record keeps the time and
/// the pristine text beside the actual one.
// C: engrave.c make_engr_at
#[test]
fn an_engraving_keeps_cs_record() {
    let mut w = wizard();
    let at = w.arena.actors[w.player_id].coord;
    w.make_engr_at(at, "Hel o", "Hello", 7, 5);
    let e = loaded(&w).level.get_engraving(at).cloned().unwrap();
    assert_eq!(e.medium, nethacked_core::engraving::EngravingMedium::Blood);
    assert_eq!(
        (e.text.as_str(), e.pristine_text.as_str()),
        ("Hel o", "Hello")
    );
    assert_eq!((e.engr_time, e.eread, e.erevealed), (7, false, false));
}

/// A question of magic shows C's words, takes only its kind of answer, and the
/// dip takes a potion's index.
// C: spell.c study_book
#[test]
fn a_question_of_magic_waits_for_its_kind_of_answer() {
    use nethacked_sim::question::{MagicAsk, QuestionKind};
    let mut w = wizard();
    let text = "Refresh your memory anyway?";
    let book = nethacked_arena::ItemId::default();
    w.ask_magic(MagicAsk::RefreshSpell { book }, text.into(), Vec::new());
    assert_eq!(w.pending_question().unwrap().kind, QuestionKind::YesNo);
    w.step_player_action(ActionAst::Answer(Reply::Text("x".into())));
    assert_eq!(loaded(&w).pending_question().unwrap().text, text);
    w.step_player_action(ActionAst::Answer(Reply::No));
    assert!(w.pending_question().is_none());
    w.ask_spell_list();
    let menu = w.pending_question().unwrap();
    assert_eq!(menu.rows.last().unwrap().text, "[sort spells]");
}
