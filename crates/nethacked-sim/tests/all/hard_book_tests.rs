//! GR2-12: a spellbook that is too hard (`spell.c` `study_book`,
//! `cursed_book`): a cursed one always, an uncursed one by chance, a blessed
//! one never, before "You begin to memorize the runes."; by the trace
//! `read-cursed-books` and by the sheet.

use nethacked_arena::ItemId;
use nethacked_core::Reply;
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_sim::oracle;
use nethacked_sim::{ActionAst, Attr, SimulationWorld};
use nethacked_types::Buc;

#[path = "support/pack.rs"]
mod pack;
use pack::{act, floor, hero, steps, HERE};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const BEGIN: &str = "You begin to memorize the runes.";
const DUST: &str = "The spellbook crumbles to dust!";
const MOVE: &str = "You can move again.";
const THREATENED: &str = "You feel threatened.";

/// A `kind` in the pack, which she has seen, or not.
fn carry(w: &mut SimulationWorld, kind: K, buc: Buc, seen: bool) -> ItemId {
    w.set_oc_name_known(kind, false);
    let id = floor(w, kind, 1, HERE);
    w.arena.items[id].buc = buc;
    if seen {
        w.observe_object(id);
    }
    w.addinv_nomerge(id, &mut Vec::new())
}

/// She reads, and the time she cannot move passes.
fn read(w: &mut SimulationWorld, id: ItemId) -> Vec<String> {
    let index = w.invent().iter().position(|i| *i == id).unwrap();
    let mut said = act(w, ActionAst::Read(index));
    if w.pending_question().is_none() {
        said.extend(come_round(w));
    }
    said
}

/// The turns of her helplessness.
fn come_round(w: &mut SimulationWorld) -> Vec<String> {
    let mut said = Vec::new();
    while w.hero.afflictions.transient.helpless > 0 && w.game_end().is_none() {
        assert_eq!(w.multi_reason(), Some("reading a book"));
        said.extend(act(w, ActionAst::Wait));
    }
    said
}

fn hp(w: &SimulationWorld) -> u32 {
    w.arena.actors[w.player_id].hp
}

/// A hero with 90 hit points who meets nobody.
fn reader() -> SimulationWorld {
    let mut w = hero();
    w.moveloop.debug_mongen = true;
    let me = &mut w.arena.actors[w.player_id];
    (me.hp, me.max_hp) = (90, 90);
    w
}

// C: spell.c study_book, cursed_book
#[test]
fn the_cursed_books_of_the_trace_are_too_hard() {
    let t = oracle::load("read-cursed-books");
    let mut w = reader();
    oracle::hero_from_header(&mut w, &t);
    let books = [(); 3].map(|()| carry(&mut w, K::SPE_FINGER_OF_DEATH, Buc::Cursed, false));
    w.attach_tape(oracle::draws(&t));
    for (book, c) in books.into_iter().zip(steps(&t)) {
        assert_eq!(read(&mut w, book), c.said);
        let gone = c.said[0].contains("explosive");
        assert_eq!(w.arena.items.get(book).is_none(), gone);
    }
    assert_eq!(w.tape_left(), 0, "C draws Rust did not make");
    assert!(w.spells.spl_book.is_empty() && !w.oc_name_known(K::SPE_FINGER_OF_DEATH));
    assert_eq!(w.acurr(Attr::Str).to_string(), t.end["St"]);
    assert_eq!(hp(&w).to_string(), t.end["hp"]);
    assert_eq!(w.scheduler.turn.to_string(), t.end["moves"]);
}

/// She reads a cursed book of level 7: `rn2(7)` is the first of `raw`.
fn misread(raw: &[u64], set: impl Fn(&mut SimulationWorld)) -> (SimulationWorld, Vec<String>) {
    let mut w = reader();
    set(&mut w);
    let book = carry(&mut w, K::SPE_FINGER_OF_DEATH, Buc::Cursed, false);
    w.attach_raw(raw.to_vec());
    let said = read(&mut w, book);
    assert!(w.spells.spl_book.is_empty());
    (w, said)
}

// C: spell.c cursed_book; sit.c take_gold
#[test]
fn a_cursed_book_does_one_of_seven_things() {
    let (w, said) = misread(&[0], |_| {});
    assert_eq!(said[0], "You feel a wrenching sensation.");
    assert_ne!(w.arena.actors[w.player_id].coord, HERE);

    let (_, said) = misread(&[1, 1], |_| {});
    assert_eq!(said, [THREATENED, MOVE]);

    let (w, said) = misread(&[2, 99, 1], |_| {});
    assert_eq!(said, ["A cloud of darkness falls upon you.", MOVE]);
    // 250 + 99 turns, of which the book took 80
    assert_eq!(w.hero.afflictions.transient.blinded, 349 - 80);

    let no_gold = "You notice you have no gold!";
    let (w, said) = misread(&[3, 1], |w| w.player_gold = 40);
    assert_eq!((said[0].as_str(), w.player_gold), (no_gold, 0));
    let (_, said) = misread(&[3, 1], |_| {});
    assert_eq!(said[0], "You feel a strange sensation.");
}

// C: spell.c cursed_book; attrib.c poison_strdmg
#[test]
fn a_poisoned_book_costs_strength() {
    let poison = "The book was coated with contact poison!";
    // (poison resistance, Strength lost and hit points lost)
    for (resists, str_lost, hurt) in [(false, 3 + 3, 8), (true, 1 + 1, 2)] {
        let (w, said) = misread(&[5, 3, 7, 1], |w| {
            w.progress.attr_base[Attr::Str.index()] = 16;
            if resists {
                w.set_intrinsic(
                    Prop::PoisonRes,
                    nethacked_data::props::intrinsic::FROMOUTSIDE,
                );
            }
        });
        assert_eq!(said[0], poison);
        assert_eq!(w.acurr(Attr::Str), 16 - str_lost, "{resists}");
        assert!(90 - hp(&w) <= hurt, "{resists}: {}", hp(&w)); // she heals meanwhile
    }
    let gloves = |w: &mut SimulationWorld| {
        let id = carry(w, K::LEATHER_GLOVES, Buc::Uncursed, true);
        w.setworn(Some(id), WornMask::W_ARMG);
    };
    let (w, said) = misread(&[5, 1], gloves);
    assert_eq!((said[0].as_str(), hp(&w)), (poison, 90));

    let (w, said) = misread(&[5, 3, 7], |w| w.arena.actors[w.player_id].hp = 1);
    assert_eq!(said[1], "You die...");
    let killer = "killed by a contact-poisoned spellbook";
    assert_eq!(w.killer_text().as_deref(), Some(killer));
}

// C: spell.c cursed_book
#[test]
fn an_exploding_book_is_gone() {
    let magic_resistant = |w: &mut SimulationWorld| {
        w.set_intrinsic(
            Prop::Antimagic,
            nethacked_data::props::intrinsic::FROMOUTSIDE,
        );
    };
    let (w, said) = misread(&[6], magic_resistant);
    let unharmed = "The book radiates explosive energy, but you are unharmed!";
    assert_eq!(said, [unharmed, MOVE]);
    assert!(hp(&w) == 90 && w.invent().is_empty());

    let face = "As you read the book, it radiates explosive energy in your face!";
    let (w, said) = misread(&[6, 9], |w| w.arena.actors[w.player_id].hp = 25);
    assert_eq!(said[..2], [face, "You die..."]); // 2 * 10 + 5
    let killer = w.killer_text();
    assert_eq!(killer.as_deref(), Some("killed by an exploding rune"));
}

// C: spell.c study_book, the chance to fail
#[test]
fn an_uncursed_book_is_too_hard_by_chance() {
    // (the book, Intelligence, lenses, the worst rnd(20) that she still reads)
    for (kind, int, lenses, worst) in [
        (K::SPE_FORCE_BOLT, 8, false, 10),      // 8 + 4 + 0 - 2 * 1
        (K::SPE_FORCE_BOLT, 8, true, 12),       // two more
        (K::SPE_FORCE_BOLT, 18, false, 20),     // always
        (K::SPE_FINGER_OF_DEATH, 18, false, 8), // 18 + 4 - 2 * 7
        (K::SPE_FINGER_OF_DEATH, 8, false, 0),  // never
    ] {
        for roll in 1..=20 {
            let mut w = reader();
            w.progress.attr_base[Attr::Int.index()] = int;
            if lenses {
                let id = carry(&mut w, K::LENSES, Buc::Uncursed, true);
                w.setworn(Some(id), WornMask::W_TOOL);
            }
            let book = carry(&mut w, kind, Buc::Uncursed, false);
            w.attach_raw(vec![roll - 1]);
            let said = read(&mut w, book);
            let begins = said[0] == BEGIN;
            assert_eq!(
                begins,
                roll <= worst,
                "{kind:?} {int} {lenses} {roll}: {said:?}"
            );
            assert_eq!(w.oc_name_known(kind), begins, "{kind:?}");
            assert_eq!(w.spells.spl_book.len(), usize::from(begins));
        }
    }
    for level in [K::SPE_FORCE_BOLT, K::SPE_FINGER_OF_DEATH] {
        let mut w = reader();
        let book = carry(&mut w, level, Buc::Blessed, false);
        assert_eq!(read(&mut w, book)[0], BEGIN);
    }
}

// C: spell.c study_book, "The spellbook crumbles to dust!"
#[test]
fn a_book_too_hard_may_crumble() {
    for (roll, crumbles) in [(0, true), (1, false), (2, false)] {
        let mut w = reader();
        let book = carry(&mut w, K::SPE_FINGER_OF_DEATH, Buc::Cursed, true);
        w.attach_raw(vec![1, roll]);
        let turn = w.scheduler.turn;
        let mut said = read(&mut w, book);
        if crumbles {
            // C asks what to call the dust before the study time
            let asked = w.pending_question().map(|q| q.text).unwrap();
            assert!(
                asked.starts_with("Call a ") && asked.ends_with(" spellbook:"),
                "{asked}"
            );
            assert_eq!(
                (said.clone(), w.scheduler.turn),
                (vec![THREATENED.into(), DUST.into()], turn)
            );
            said.extend(act(&mut w, ActionAst::Answer(Reply::Quit)));
            said.extend(come_round(&mut w));
        }
        let dust = crumbles.then_some(DUST);
        let want: Vec<&str> = [THREATENED].into_iter().chain(dust).chain([MOVE]).collect();
        assert_eq!(said, want);
        assert_eq!(w.arena.items.get(book).is_none(), crumbles);
        assert_eq!(w.scheduler.turn, turn + 80); // 8 * oc_delay, level 7
    }
}
