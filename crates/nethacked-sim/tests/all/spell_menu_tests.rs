//! M7a S1: the menu of the spells she knows (C spell.c `dovspell`,
//! `sortspells`), the protection that thickens (`cast_protection`) and who may
//! jump (apply.c `jump`), through the player's own commands.

use nethacked_core::{ActionAst, Reply};
use nethacked_data::ItemKindId as K;
use nethacked_sim::spell::{Spell, KEEN};
use nethacked_sim::{CharacterConfig, GameEvent, RoleId, SimulationWorld};

/// A wizard who knows `books`, of these levels, and nothing else.
fn wizard(books: &[(K, u8)]) -> SimulationWorld {
    let config = CharacterConfig {
        role: RoleId::Wizard,
        ..CharacterConfig::default()
    };
    let mut w = SimulationWorld::new_with_character(7, config);
    let spell = |&(sp_id, sp_lev): &(K, u8)| Spell {
        sp_id,
        sp_lev: sp_lev as _,
        sp_know: KEEN,
    };
    w.spells.spl_book = books.iter().map(spell).collect();
    (w.player_pw, w.player_max_pw) = (100, 100);
    w
}

fn said<'a>(events: &'a [GameEvent]) -> Vec<&'a str> {
    let line = |e: &'a GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.as_str()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

fn pick(w: &mut SimulationWorld, row: usize) {
    w.step_player_action(ActionAst::Answer(Reply::Picks(vec![(row, 0)])));
}

fn order(w: &SimulationWorld) -> Vec<K> {
    w.spells.spl_book.iter().map(|s| s.sp_id).collect()
}

const THREE: [(K, u8); 3] = [(K::SPE_SLEEP, 3), (K::SPE_FORCE_BOLT, 1), (K::SPE_DIG, 5)];

/// Two picks swap two spells, and the list comes up again.
#[test]
fn two_picks_swap_two_spells_and_take_no_time() {
    let mut w = wizard(&THREE);
    let turn = w.scheduler.turn;
    w.step_player_action(ActionAst::KnownSpells);
    pick(&mut w, 0);
    pick(&mut w, 2);
    assert_eq!(order(&w), [K::SPE_DIG, K::SPE_FORCE_BOLT, K::SPE_SLEEP]);
    assert!(w.pending_question().is_some());
    w.step_player_action(ActionAst::Answer(Reply::Quit));
    assert!(w.pending_question().is_none());
    assert_eq!(w.scheduler.turn, turn);
}

/// A sorted list keeps the letters, until `z` makes the order the book's.
#[test]
fn a_sorted_list_moves_the_book_only_when_it_is_retained() {
    let mut w = wizard(&THREE);
    let sort = |w: &mut SimulationWorld, how| {
        pick(w, 3); // "[sort spells]"
        pick(w, how);
    };
    w.step_player_action(ActionAst::KnownSpells);
    sort(&mut w, 2); // by level, lowest first
    let letters: String = w.spell_rows().iter().map(|r| r.letter).collect();
    assert_eq!(letters, "bac");
    assert_eq!(order(&w)[0], K::SPE_SLEEP);
    sort(&mut w, 8); // reassign the casting letters
    assert_eq!(order(&w), [K::SPE_FORCE_BOLT, K::SPE_SLEEP, K::SPE_DIG]);
}

/// Without boots, spell or a Knight's legs she does not jump, and no time goes.
#[test]
fn a_hero_who_cannot_jump_is_told_so() {
    let mut w = wizard(&[]);
    let turn = w.scheduler.turn;
    let events = w.step_player_action(ActionAst::Jump);
    assert_eq!(said(&events), ["You can't jump very far."]);
    assert_eq!(w.scheduler.turn, turn);
}

/// C's gain at level 1 is `1 - uspellprot / 4` with a natural armor class of
/// ten: the first casting gives one, and a hero who has four gains nothing.
#[test]
fn protection_thickens_until_it_gains_nothing() {
    for (had, has, line) in [
        (
            0,
            1,
            "The air around you begins to shimmer with a golden haze.",
        ),
        (4, 4, "Your skin feels warm for a moment."),
    ] {
        let mut w = wizard(&[(K::SPE_PROTECTION, 1)]);
        w.progress.uspellprot = had;
        let took = (0..40).any(|_| {
            w.player_pw = 100;
            said(&w.step_player_action(ActionAst::CastAsk(0))).contains(&line)
        });
        assert!(took, "{line}");
        assert_eq!(w.progress.uspellprot, has);
    }
}
