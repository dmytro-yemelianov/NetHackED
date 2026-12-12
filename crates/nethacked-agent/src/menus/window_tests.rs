//! Tests of `menus/window.rs`.

use super::*;

fn auto(text: &str) -> MenuItem {
    MenuItem {
        text: text.into(),
        keys: "a".into(),
        auto: true,
        ..MenuItem::default()
    }
}
fn fixed(text: &str, keys: &str) -> MenuItem {
    MenuItem {
        text: text.into(),
        keys: keys.into(),
        ..MenuItem::default()
    }
}
fn heading(text: &str) -> MenuItem {
    MenuItem {
        text: text.into(),
        heading: true,
        ..MenuItem::default()
    }
}
fn press(w: &mut MenuWindow, keys: &str) -> MenuStep {
    keys.chars().map(|c| w.key(c)).last().unwrap()
}
fn done(a: Answer) -> MenuStep {
    MenuStep::Done(a)
}
fn autos(n: usize) -> Vec<MenuItem> {
    (0..n).map(|i| auto(&format!("row {i}"))).collect()
}

#[test]
fn letters_start_again_on_each_page() {
    let mut rows = vec![heading("Weapons")];
    rows.extend(autos(5));
    let w = MenuWindow::new(rows, MenuMode::Any, 3);
    let letters: Vec<_> = (0..6).map(|r| w.letter(r)).collect();
    assert_eq!(
        letters,
        [None, Some('a'), Some('b'), Some('a'), Some('b'), Some('c')]
    );
    assert_eq!(w.page_label(), Some((1, 2)));
}

#[test]
fn a_page_goes_past_z_to_capitals() {
    let w = MenuWindow::new(autos(54), MenuMode::Any, 0);
    assert_eq!(w.letter(25), Some('z'));
    assert_eq!(w.letter(26), Some('A'));
    assert_eq!(w.letter(51), Some('Z'));
    assert_eq!(w.page_label(), None);
}

#[test]
fn rows_with_their_own_letters_keep_them_and_take_none_of_the_window() {
    let rows = vec![
        fixed("gold", "$"),
        auto("x"),
        fixed("pick", "iy"),
        auto("y"),
    ];
    let w = MenuWindow::new(rows, MenuMode::Any, 0);
    let letters: Vec<_> = (0..4).map(|r| w.letter(r)).collect();
    assert_eq!(letters, [Some('$'), Some('a'), Some('i'), Some('b')]);
}

#[test]
fn plain_lines_and_headings_cannot_be_picked() {
    let rows = vec![heading("H"), fixed("note", ""), auto("x")];
    let mut w = MenuWindow::new(rows, MenuMode::Any, 0);
    assert_eq!(w.letter(1), None);
    assert_eq!(press(&mut w, "a\n"), done(Answer::Menu(vec![2])));
    let mut w = MenuWindow::new(vec![heading("H"), fixed("note", "")], MenuMode::Any, 0);
    assert_eq!(press(&mut w, ".\n"), done(Answer::Menu(vec![])));
}

#[test]
fn a_letter_picks_only_on_its_own_page() {
    let mut w = MenuWindow::new(autos(4), MenuMode::Any, 2);
    // 'a' on page 1 is row 0; on page 2 it is row 2.
    press(&mut w, "a>a");
    assert_eq!((w.ticked(0), w.ticked(2)), (Some(0), Some(0)));
    assert_eq!(press(&mut w, "a\n"), done(Answer::Menu(vec![0])));
}

#[test]
fn a_count_before_a_letter_goes_with_the_pick() {
    let mut w = MenuWindow::new(autos(3), MenuMode::Any, 0);
    let step = press(&mut w, "12ab\n");
    assert_eq!(step, done(Answer::MenuCounts(vec![(0, 12), (1, 0)])));
}

#[test]
fn a_count_is_for_one_letter_and_zero_starts_none() {
    let mut w = MenuWindow::new(autos(3), MenuMode::Any, 0);
    assert_eq!(
        press(&mut w, "0a3b\n"),
        done(Answer::MenuCounts(vec![(0, 0), (1, 3)]))
    );
    // A count on a ticked row changes the count, it does not untick.
    let mut w = MenuWindow::new(autos(1), MenuMode::Any, 0);
    press(&mut w, "a4a");
    assert_eq!(w.ticked(0), Some(4));
    press(&mut w, "a");
    assert_eq!(w.ticked(0), None);
}

#[test]
fn escape_stops_a_count_before_it_cancels() {
    let mut w = MenuWindow::new(autos(2), MenuMode::Any, 0);
    assert_eq!(press(&mut w, "5\x1b"), MenuStep::Continue);
    assert_eq!(w.typed_count(), None);
    press(&mut w, "a");
    assert_eq!(w.ticked(0), Some(0));
    assert_eq!(w.key('\x1b'), done(Answer::Cancel));
}

#[test]
fn closing_without_a_pick_is_not_a_cancel() {
    let mut w = MenuWindow::new(autos(2), MenuMode::Any, 0);
    assert_eq!(w.key('\n'), done(Answer::Menu(vec![])));
    let mut w = MenuWindow::new(autos(2), MenuMode::One, 0);
    assert_eq!(w.key(' '), done(Answer::Menu(vec![])));
}

#[test]
fn one_pick_ends_at_the_letter_with_its_count() {
    let mut w = MenuWindow::new(autos(3), MenuMode::One, 0);
    assert_eq!(press(&mut w, "2b"), done(Answer::MenuCounts(vec![(1, 2)])));
}

#[test]
fn paging_keys_and_space() {
    let mut w = MenuWindow::new(autos(7), MenuMode::Any, 3);
    assert_eq!(w.page_count(), 3);
    press(&mut w, ">>");
    assert_eq!(w.page(), 2);
    press(&mut w, ">");
    assert_eq!(w.page(), 2);
    press(&mut w, "<");
    assert_eq!(w.page(), 1);
    press(&mut w, "^");
    assert_eq!(w.page(), 0);
    press(&mut w, "|");
    assert_eq!(w.page(), 2);
    // Space turns the page, and ends the menu on the last one.
    press(&mut w, "^ ");
    assert_eq!(w.page(), 1);
    assert_eq!(press(&mut w, "  "), done(Answer::Menu(vec![])));
}

#[test]
fn page_and_menu_wide_keys() {
    let mut w = MenuWindow::new(autos(4), MenuMode::Any, 2);
    press(&mut w, ",");
    assert_eq!(
        (w.ticked(0), w.ticked(1), w.ticked(2)),
        (Some(0), Some(0), None)
    );
    press(&mut w, "~");
    assert_eq!(w.ticked(0), None);
    press(&mut w, ".");
    assert_eq!(w.ticked(3), Some(0));
    press(&mut w, "@");
    assert_eq!(w.ticked(3), None);
    press(&mut w, ".\\");
    assert_eq!((w.ticked(0), w.ticked(2)), (None, Some(0)));
    press(&mut w, "-");
    assert_eq!(w.ticked(2), None);
}

#[test]
fn select_keys_do_nothing_in_a_one_pick_menu() {
    let mut w = MenuWindow::new(autos(3), MenuMode::One, 0);
    press(&mut w, ".,~@");
    assert_eq!(w.key('\n'), done(Answer::Menu(vec![])));
}

#[test]
fn a_group_key_ticks_every_row_of_its_group() {
    let rows = vec![
        fixed("spear", "a)"),
        fixed("dagger", "b)"),
        fixed("shield", "c["),
    ];
    let mut w = MenuWindow::new(rows, MenuMode::Any, 0);
    assert_eq!(press(&mut w, ")\n"), done(Answer::Menu(vec![0, 1])));
    let mut w = MenuWindow::new(
        vec![fixed("spear", "a)"), fixed("dagger", "b)")],
        MenuMode::One,
        0,
    );
    // Two rows share the group: a one-pick menu does not take it.
    assert_eq!(press(&mut w, ")"), MenuStep::Continue);
}

#[test]
fn a_one_pick_group_key_that_stands_for_one_row_picks_it() {
    let rows = vec![fixed("yes", "iy"), fixed("no", "on")];
    let mut w = MenuWindow::new(rows, MenuMode::One, 0);
    assert_eq!(w.key('n'), done(Answer::Menu(vec![1])));
}

#[test]
fn gold_is_picked_from_a_page_that_does_not_show_it() {
    let mut rows = vec![fixed("gold", "$)")];
    rows.extend(autos(3));
    let mut w = MenuWindow::new(rows, MenuMode::Any, 2);
    press(&mut w, ">$");
    assert_eq!(w.ticked(0), Some(0));
}

#[test]
fn a_digit_is_a_group_key_until_a_count_starts() {
    let rows = vec![fixed("coins", "a0"), fixed("x", "b")];
    let mut w = MenuWindow::new(rows, MenuMode::Any, 0);
    press(&mut w, "0");
    assert_eq!(w.ticked(0), Some(0));
    assert_eq!(w.typed_count(), None);
}

#[test]
fn a_menu_with_no_pick_pages_and_any_other_key_closes_it() {
    let mut w = MenuWindow::new(autos(5), MenuMode::None, 2);
    press(&mut w, ">");
    assert_eq!(w.page(), 1);
    assert_eq!(w.key('x'), done(Answer::Cancel));
    let mut w = MenuWindow::new(autos(2), MenuMode::None, 5);
    assert_eq!(w.key('>'), done(Answer::Cancel));
    let mut w = MenuWindow::new(autos(5), MenuMode::None, 3);
    assert_eq!(press(&mut w, "  "), done(Answer::Cancel));
}

#[test]
fn search_ticks_the_rows_that_match() {
    let rows = vec![auto("Dagger"), auto("long sword"), auto("dwarvish dagger")];
    let mut w = MenuWindow::new(rows, MenuMode::Any, 0);
    assert_eq!(w.key(':'), MenuStep::Search);
    w.search(Some("DAGG"));
    assert_eq!(
        (w.ticked(0), w.ticked(1), w.ticked(2)),
        (Some(0), None, Some(0))
    );
    assert_eq!(w.key(':'), MenuStep::Search);
    assert_eq!(w.search(None), MenuStep::Continue);
    let mut w = MenuWindow::new(autos(3), MenuMode::One, 0);
    w.key(':');
    assert_eq!(w.search(Some("row")), done(Answer::Menu(vec![0])));
}

#[test]
fn a_new_page_size_keeps_the_first_row_in_view() {
    let mut w = MenuWindow::new(autos(10), MenuMode::Any, 3);
    press(&mut w, ">>");
    assert_eq!(w.page_range(), 6..9);
    w.set_per_page(2);
    assert_eq!(w.page_range(), 6..8);
    assert_eq!(w.letter(6), Some('a'));
}

#[test]
fn an_overflowing_count_starts_again() {
    // The 19th nine overflows C's long: the count is dropped (`continue`
    // with `reset_count`), and the 20th digit starts a new one.
    let mut w = MenuWindow::new(autos(1), MenuMode::Any, 0);
    press(&mut w, "99999999999999999999a");
    assert_eq!(w.ticked(0), Some(9));
}

#[test]
fn search_matches_the_whole_row_string_with_its_letter() {
    // C: wintty.c tty_add_menu builds "%c - " before the text, tty_end_menu puts the
    // letter in str[0], and MENU_SEARCH runs pmatchi("*text*", curr->str).
    let rows = || {
        vec![
            auto("3 +0 spears"),
            auto("a +0 long sword"),
            auto("an apple"),
        ]
    };
    for (text, ticked) in [
        ("b - ", [None, Some(0), None]),
        ("b", [None, Some(0), None]),
        ("b - a", [None, Some(0), None]),
        ("-", [Some(0), Some(0), Some(0)]),
        ("long", [None, Some(0), None]),
    ] {
        let mut w = MenuWindow::new(rows(), MenuMode::Any, 0);
        w.search(Some(text));
        assert_eq!(
            (w.ticked(0), w.ticked(1), w.ticked(2)),
            tuple(ticked),
            "{text}"
        );
    }
    let mut w = MenuWindow::new(rows(), MenuMode::One, 0);
    assert_eq!(w.search(Some("b - ")), done(Answer::Menu(vec![1])));
}

fn tuple(t: [Option<u32>; 3]) -> (Option<u32>, Option<u32>, Option<u32>) {
    (t[0], t[1], t[2])
}

#[test]
fn a_list_window_of_several_pages_ignores_next_on_the_last_and_previous_on_the_first() {
    // C: wintty.c process_menu_window: MENU_NEXT_PAGE on the last page does nothing
    // unless it is ' ', MENU_PREVIOUS_PAGE acts only when curr_page != 0.
    let mut w = MenuWindow::new(autos(5), MenuMode::None, 2);
    assert_eq!(w.key('<'), MenuStep::Continue);
    press(&mut w, ">>");
    assert_eq!((w.page(), w.key('>')), (2, MenuStep::Continue));
    assert_eq!(w.page(), 2);
    assert_eq!(w.key('x'), done(Answer::Cancel));
}
