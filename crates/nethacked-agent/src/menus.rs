//! The object menus of C's `pickup.c`: `query_category` asks for kinds of
//! objects, `query_objlist` for objects. The commands that use them say what
//! they list with C's flags, and read the picks; a menu answer is read here
//! alone, so that each takes picks with and without counts.
//!
//! Naming an object observes it (C `doname`), so the menus take the world by
//! `&mut`. A prompt that is built again for the next answer finds the objects
//! already seen.

// Every error is an Ask or a Refused reply, never the large Done.
#![allow(clippy::result_large_err)]

use nethacked_arena::ItemId;
use nethacked_sim::{SimulationWorld, INVLET_BASIC};
use nethacked_types::ItemClass;

use crate::command::{
    inventory_letter, refuse, Answer, MenuItem, MenuMode, Prompt, PromptKind, Reply,
};
use crate::getobj::Answers;

mod category;
mod objlist;
pub mod window;

pub(crate) use category::{is_worn, query_category, CategoryFlags, Filter, Pick};
pub(crate) use objlist::{query_objlist, Objlist, ObjlistFlags};

/// A line of a menu and what it picks; `None` is a line that is no choice.
pub(crate) type Row<T> = (Option<T>, MenuItem);

/// The question of a menu (C `end_menu`, `select_menu`).
pub(crate) struct MenuAsk<'a> {
    /// The prompt's id after `select_menu:`.
    pub id: &'a str,
    /// Empty where C gives `end_menu` no prompt.
    pub title: String,
    pub how: MenuMode,
}

impl Answer {
    /// The rows a menu answer picks, each with the count typed before its
    /// letter, 0 for none. `None`: no answer to a menu.
    pub(crate) fn picks(&self) -> Option<Vec<(usize, u32)>> {
        match self {
            Answer::Menu(rows) => Some(rows.iter().map(|row| (*row, 0)).collect()),
            Answer::MenuCounts(rows) => Some(rows.clone()),
            _ => None,
        }
    }
}

impl MenuAsk<'_> {
    /// Shows the menu, or reads the next answer: the picks in the order of the
    /// menu, with their counts (0: none typed). `None` is an escape, which C
    /// tells from a menu closed without a pick.
    // C: windows.c select_menu
    pub(crate) fn select<T: Copy>(
        self,
        mut rows: Vec<Row<T>>,
        answers: &mut Answers,
    ) -> Result<Option<Vec<(T, u32)>>, Reply> {
        let mut picks = match answers.take() {
            None => return Err(self.ask(&mut rows)),
            Some(Answer::Cancel) => return Ok(None),
            Some(answer) => answer.picks().ok_or_else(|| refuse(""))?,
        };
        picks.sort_by_key(|(row, _)| *row);
        picks.dedup_by_key(|(row, _)| *row);
        let pick = |(row, count): (usize, u32)| Some((rows.get(row)?.0?, count));
        let mut picked: Vec<(T, u32)> = picks.into_iter().filter_map(pick).collect();
        if self.how == MenuMode::One {
            picked.truncate(1);
        }
        Ok(Some(picked))
    }

    fn ask<T>(self, rows: &mut [Row<T>]) -> Reply {
        auto_letters(rows);
        if self.how == MenuMode::One {
            lone_accelerators(rows);
        }
        Reply::Ask(Prompt {
            id: format!("select_menu:{}", self.id),
            text: self.title,
            kind: PromptKind::Menu {
                items: rows.iter().map(|(_, item)| item.clone()).collect(),
                mode: self.how,
            },
        })
    }
}

/// Gives the rows without a letter theirs: `a`-`z`, then `A`-`Z`, and again
/// from `a`, as each page of C's window does.
// C: wintty.c tty_end_menu
fn auto_letters<T>(rows: &mut [Row<T>]) {
    let mut letters = (0..INVLET_BASIC).map(inventory_letter).cycle();
    for (pick, item) in rows {
        if pick.is_some() && item.auto {
            item.keys.insert_str(0, &String::from_iter(letters.next()));
        }
    }
}

/// In a menu that takes one pick, a second key works only when it stands for
/// one row.
// C: wintty.c process_menu_window
fn lone_accelerators<T>(rows: &mut [Row<T>]) {
    let groups: Vec<char> = rows
        .iter()
        .flat_map(|(_, item)| item.keys.chars().skip(1))
        .collect();
    for (_, item) in rows {
        let mut first = true;
        item.keys.retain(|key| {
            std::mem::take(&mut first) || groups.iter().filter(|g| **g == key).count() == 1
        });
    }
}

/// The text window of `cmd`, which any answer closes.
// C: windows.c display_nhwindow
pub(crate) fn window(cmd: &str, lines: Vec<String>) -> Reply {
    Reply::Ask(Prompt {
        id: format!("display_nhwindow:{cmd}"),
        text: String::new(),
        kind: PromptKind::Page { lines },
    })
}

/// A line with the keys that pick it; the first is shown.
pub(crate) fn line(text: impl Into<String>, keys: impl Into<String>) -> MenuItem {
    MenuItem {
        text: text.into(),
        keys: keys.into(),
        ..MenuItem::default()
    }
}

/// A line whose letter the window gives (C `add_menu` with the selector 0);
/// `group` is its second key.
pub(crate) fn auto_line(text: impl Into<String>, group: Option<char>) -> MenuItem {
    MenuItem {
        auto: true,
        ..line(text, String::from_iter(group))
    }
}

/// C `add_menu_heading`.
pub(crate) fn heading(text: impl Into<String>) -> MenuItem {
    MenuItem {
        heading: true,
        ..line(text, "")
    }
}

pub(crate) fn class(w: &SimulationWorld, id: ItemId) -> ItemClass {
    let item = w.arena.items.get(id);
    item.map_or(ItemClass::Illegal, |item| item.class)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys_of(rows: &[Row<usize>]) -> Vec<&str> {
        rows.iter().map(|(_, item)| item.keys.as_str()).collect()
    }

    #[test]
    fn a_window_gives_letters_to_the_rows_without_one() {
        let mut rows: Vec<Row<usize>> = vec![
            (None, heading("Coins")),
            (Some(0), line("gold", "$")),
            (None, heading("Weapons")),
        ];
        rows.extend((1..=53).map(|i| (Some(i), auto_line("dagger", Some(')')))));
        auto_letters(&mut rows);
        let keys = keys_of(&rows);
        assert_eq!(keys[..5], ["", "$", "", "a)", "b)"]);
        assert_eq!(keys[28..30], ["z)", "A)"]);
        assert_eq!(keys[54..], ["Z)", "a)"]);
    }

    #[test]
    fn one_pick_takes_no_key_that_stands_for_two_rows() {
        let mut rows: Vec<Row<usize>> = ["a)", "b)", "c[", "$"]
            .into_iter()
            .enumerate()
            .map(|(i, keys)| (Some(i), line("", keys)))
            .collect();
        lone_accelerators(&mut rows);
        assert_eq!(keys_of(&rows), ["a", "b", "c[", "$"]);
    }

    #[test]
    fn picks_come_in_menu_order_once_each() {
        let rows = || -> Vec<Row<char>> {
            let item = |c| (Some(c), line("", c));
            vec![(None, heading("")), item('a'), item('b')]
        };
        let select = |how, answer| {
            let ask = MenuAsk {
                id: "test",
                title: String::new(),
                how,
            };
            ask.select(rows(), &mut Answers::new(&[answer])).unwrap()
        };
        let any = |answer| select(MenuMode::Any, answer);
        let counted = Answer::MenuCounts(vec![(2, 7), (1, 0), (2, 3), (9, 1), (0, 1)]);
        assert_eq!(any(counted), Some(vec![('a', 0), ('b', 7)]));
        assert_eq!(any(Answer::Menu(vec![])), Some(vec![]));
        assert_eq!(any(Answer::Cancel), None);
        let one = select(MenuMode::One, Answer::Menu(vec![2, 1]));
        assert_eq!(one, Some(vec![('a', 0)]));
    }
}
