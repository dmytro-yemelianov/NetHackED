//! The keys of a menu window, as C's tty `process_menu_window` reads them,
//! with no drawing: a frontend draws `MenuWindow::page_rows`, feeds it the keys
//! and sends the answer it ends with.
//!
//! The window letters the rows that C gave no letter (`MenuItem::auto`): `a`
//! to `z`, `A` to `Z`, and again from `a` on each page. A count typed before a
//! row's letter goes with the pick.

use std::ops::Range;

use nethacked_sim::INVLET_BASIC;

use crate::command::{inventory_letter, Answer, MenuItem, MenuMode};

/// Rows past which a count overflows C's `long` (`AppendLongDigit`).
const COUNT_MAX: u64 = i64::MAX as u64;

/// What a key did.
#[derive(Debug, Clone, PartialEq)]
pub enum MenuStep {
    /// Nothing ends; draw the window again (page, ticks) and read on.
    Continue,
    /// `:` asked for a text to search for: read a line, then call
    /// [`MenuWindow::search`] with it (`None` for an escape).
    Search,
    /// The window is over; send this answer.
    Done(Answer),
}

/// A menu window: its rows, its pages and what is ticked.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuWindow {
    items: Vec<MenuItem>,
    mode: MenuMode,
    per_page: usize,
    page: usize,
    /// The letter that picks each row in this paging; `None`: not a choice.
    letters: Vec<Option<char>>,
    /// `None`: not ticked; `Some(0)`: all of the stack; `Some(n)`: n of it.
    ticked: Vec<Option<u32>>,
    /// The digits typed so far; `counting` once one was not a leading zero.
    count: u64,
    counting: bool,
    /// C `gacc`: the group accelerators the window accepts.
    gacc: Vec<char>,
}

impl MenuWindow {
    /// `per_page` rows to a page (C `lmax`); 0 puts every row on one page.
    pub fn new(items: Vec<MenuItem>, mode: MenuMode, per_page: usize) -> Self {
        let mut window = MenuWindow {
            ticked: vec![None; items.len()],
            letters: Vec::new(),
            gacc: Vec::new(),
            items,
            mode,
            per_page,
            page: 0,
            count: 0,
            counting: false,
        };
        window.layout();
        window
    }

    /// The screen changed: the rows go to pages again, and the letters of the
    /// window's rows with them. The page that held the first row stays.
    pub fn set_per_page(&mut self, per_page: usize) {
        let first = self.page_range().start;
        self.per_page = per_page;
        self.page = if per_page == 0 { 0 } else { first / per_page };
        self.layout();
    }

    pub fn items(&self) -> &[MenuItem] {
        &self.items
    }

    pub fn mode(&self) -> &MenuMode {
        &self.mode
    }

    pub fn page(&self) -> usize {
        self.page
    }

    pub fn page_count(&self) -> usize {
        if self.per_page == 0 {
            1
        } else {
            self.items.len().div_ceil(self.per_page).max(1)
        }
    }

    /// The rows on the page shown (C `plist[curr_page]`).
    pub fn page_range(&self) -> Range<usize> {
        if self.per_page == 0 {
            return 0..self.items.len();
        }
        let start = (self.page * self.per_page).min(self.items.len());
        start..(start + self.per_page).min(self.items.len())
    }

    /// The letter drawn before a row; `None` for headings and plain lines.
    pub fn letter(&self, row: usize) -> Option<char> {
        self.letters.get(row).copied().flatten()
    }

    /// What is ticked at a row: `Some(0)` is all of it, `Some(n)` is n.
    pub fn ticked(&self, row: usize) -> Option<u32> {
        self.ticked.get(row).copied().flatten()
    }

    /// The digits typed so far, for a frontend that shows them.
    pub fn typed_count(&self) -> Option<u64> {
        self.counting.then_some(self.count)
    }

    /// The `(1 of 2)` of the page line: `(page, pages)`; `None` on one page.
    pub fn page_label(&self) -> Option<(usize, usize)> {
        (self.page_count() > 1).then(|| (self.page + 1, self.page_count()))
    }

    /// C `tty_end_menu`: letters to the rows without one, from `a` on each
    /// page; C `process_menu_window`: the group accelerators.
    fn layout(&mut self) {
        self.letters = vec![None; self.items.len()];
        let mut next = 0;
        for (row, item) in self.items.iter().enumerate() {
            if self.per_page != 0 && row % self.per_page == 0 {
                next = 0;
            }
            if item.heading || item.keys.is_empty() {
                continue;
            }
            self.letters[row] = if item.auto {
                next += 1;
                Some(inventory_letter((next - 1) % INVLET_BASIC))
            } else {
                item.keys.chars().next()
            };
        }
        self.gacc.clear();
        if self.mode == MenuMode::None {
            return;
        }
        let mut seen: Vec<(char, usize)> = Vec::new();
        for item in &self.items {
            for key in item.keys.chars().skip(1) {
                match seen.iter_mut().find(|(c, _)| *c == key) {
                    Some((_, n)) => *n += 1,
                    None => seen.push((key, 1)),
                }
            }
        }
        // Gold: `$` is both a letter and a group accelerator, so that it picks
        // the gold from a page that does not show it (wintty.c:1348-1353).
        let gold = !seen.is_empty() && self.items.iter().any(|i| i.keys.starts_with('$'));
        for (key, n) in seen {
            if self.mode == MenuMode::Any || n == 1 {
                self.gacc.push(key);
            }
        }
        if gold && self.mode == MenuMode::Any {
            self.gacc.push('$');
        }
    }

    /// Whether `key` is a group accelerator of the row.
    fn in_group(&self, row: usize, key: char) -> bool {
        let item = &self.items[row];
        self.letters[row].is_some()
            && (item.keys.chars().skip(1).any(|k| k == key)
                || (key == '$' && item.keys.starts_with('$')))
    }

    /// One key: `'\n'` and `'\r'` are Enter, `'\x1b'` is Escape.
    // C: wintty.c process_menu_window
    pub fn key(&mut self, key: char) -> MenuStep {
        if self.mode == MenuMode::None {
            return self.none_key(key);
        }
        // A letter shown on this page wins over a menu command, in a menu that
        // takes one pick the group accelerators with it (wintty.c:1558).
        let explicit = self.page_range().any(|row| self.letter(row) == Some(key))
            || (self.mode == MenuMode::One && self.gacc.contains(&key));
        let mut keep_count = false;
        let step = if explicit {
            self.explicit(key)
        } else {
            self.command(key, &mut keep_count)
        };
        if !keep_count {
            self.counting = false;
            self.count = 0;
        }
        step
    }

    /// A key that is no letter of the page: a count digit, a menu command or
    /// a group accelerator. `keep_count`: the typed count goes on.
    fn command(&mut self, key: char, keep_count: &mut bool) -> MenuStep {
        match key {
            '0'..='9' => {
                if !self.counting && self.gacc.contains(&key) {
                    return self.group(key);
                }
                *keep_count = self.digit(key);
            }
            '\x1b' if !self.counting => return MenuStep::Done(Answer::Cancel),
            '\n' | '\r' => return self.finish(),
            ' ' | '>' | '<' | '^' | '|' => return self.paging(key),
            ',' | '\\' | '~' | '.' | '-' | '@' => self.select_keys(key),
            ':' => {
                *keep_count = true;
                return MenuStep::Search;
            }
            c if self.gacc.contains(&c) => return self.group(c),
            _ => {}
        }
        MenuStep::Continue
    }

    fn paging(&mut self, key: char) -> MenuStep {
        let last = self.page_count() - 1;
        match key {
            ' ' | '>' if self.page < last => self.page += 1,
            ' ' => return self.finish(),
            '<' => self.page = self.page.saturating_sub(1),
            '^' => self.page = 0,
            '|' => self.page = last,
            _ => {}
        }
        MenuStep::Continue
    }

    /// The keys that tick or untick a page or the whole menu.
    fn select_keys(&mut self, key: char) {
        let (page, all) = (self.page_range(), 0..self.items.len());
        match key {
            ',' => self.set_rows(page, true),
            '\\' => self.set_rows(page, false),
            '~' => self.invert(page),
            '.' => self.set_rows(all, true),
            '-' => self.set_rows(all, false),
            _ => self.invert(all),
        }
    }

    /// Its text, once `:` asked for it: ticks every row that matches
    /// `*text*`, case ignored, and ends a menu that takes one pick on the first.
    pub fn search(&mut self, text: Option<&str>) -> MenuStep {
        let counted = self.take_count();
        let Some(text) = text.filter(|t| !t.is_empty() && !t.starts_with('\x1b')) else {
            return MenuStep::Continue;
        };
        let pattern = format!("*{text}*");
        for row in 0..self.items.len() {
            // C: wintty.c MENU_SEARCH matches curr->str, which starts "x - " with the row's letter.
            let Some(letter) = self.letters[row] else {
                continue;
            };
            if glob_ignoring_case(&pattern, &format!("{letter} - {}", self.items[row].text)) {
                self.toggle(row, counted);
                if self.mode == MenuMode::One {
                    return self.finish();
                }
            }
        }
        MenuStep::Continue
    }

    /// C `PICK_NONE`: the paging keys turn pages of a long window; any other
    /// key, and space on the last page, ends it.
    fn none_key(&mut self, key: char) -> MenuStep {
        let last = self.page_count() - 1;
        match key {
            '>' | ' ' if self.page < last => self.page += 1,
            '<' if self.page > 0 => self.page -= 1,
            // C: MENU_NEXT_PAGE on the last page and MENU_PREVIOUS_PAGE on the first do nothing.
            '>' | '<' if last > 0 => {}
            '^' if self.page_count() > 1 => self.page = 0,
            '|' if self.page_count() > 1 => self.page = last,
            _ => return MenuStep::Done(Answer::Cancel),
        }
        MenuStep::Continue
    }

    /// A letter of this page, or a group accelerator in a one-pick menu.
    fn explicit(&mut self, key: char) -> MenuStep {
        let counted = self.take_count();
        if self.gacc.contains(&key) {
            return self.group_counted(key, counted);
        }
        if let Some(row) = self.page_range().find(|r| self.letter(*r) == Some(key)) {
            self.toggle(row, counted);
            if self.mode == MenuMode::One {
                return self.finish();
            }
        }
        MenuStep::Continue
    }

    fn group(&mut self, key: char) -> MenuStep {
        let counted = self.take_count();
        self.group_counted(key, counted)
    }

    /// C `invert_all` with a group accelerator.
    fn group_counted(&mut self, key: char, counted: Option<u32>) -> MenuStep {
        for row in 0..self.items.len() {
            if !self.in_group(row, key) {
                continue;
            }
            self.ticked[row] = match self.ticked[row] {
                Some(_) => None,
                None => Some(counted.unwrap_or(0)),
            };
        }
        if self.mode == MenuMode::One {
            return self.finish();
        }
        MenuStep::Continue
    }

    /// The count typed, taken for a pick; `None` when none was typed.
    fn take_count(&mut self) -> Option<u32> {
        let counted = self
            .counting
            .then(|| u32::try_from(self.count).unwrap_or(u32::MAX));
        self.counting = false;
        self.count = 0;
        counted
    }

    /// A digit of a count; the count is kept for the next key. An overflow
    /// drops it, as C does. Returns whether the count goes on.
    fn digit(&mut self, key: char) -> bool {
        let d = u64::from(key as u8 - b'0');
        if self.count > COUNT_MAX / 10 || (self.count == COUNT_MAX / 10 && d > COUNT_MAX % 10) {
            return false;
        }
        self.count = self.count * 10 + d;
        // A leading zero starts no count.
        self.counting = self.count != 0;
        self.counting
    }

    /// C `toggle_menu_curr`.
    fn toggle(&mut self, row: usize, counted: Option<u32>) {
        self.ticked[row] = match (self.ticked[row], counted) {
            (Some(_), Some(n)) | (None, Some(n)) => Some(n),
            (Some(_), None) => None,
            (None, None) => Some(0),
        };
    }

    /// C `set_all_on_page`, `unset_all_on_page` and the whole-menu loops
    /// (select a page ticks only in a menu that takes any number).
    fn set_rows(&mut self, rows: Range<usize>, on: bool) {
        if on && self.mode != MenuMode::Any {
            return;
        }
        for row in rows {
            if self.letters[row].is_some() {
                match (on, self.ticked[row]) {
                    (true, None) => self.ticked[row] = Some(0),
                    (false, Some(_)) => self.ticked[row] = None,
                    _ => {}
                }
            }
        }
    }

    /// C `invert_all_on_page`, `invert_all`.
    fn invert(&mut self, rows: Range<usize>) {
        if self.mode != MenuMode::Any {
            return;
        }
        for row in rows {
            if self.letters[row].is_some() {
                self.ticked[row] = self.ticked[row].map_or(Some(0), |_| None);
            }
        }
    }

    /// Enter: the ticked rows in menu order, with counts where one was typed.
    fn finish(&self) -> MenuStep {
        let picks: Vec<(usize, u32)> = self
            .ticked
            .iter()
            .enumerate()
            .filter_map(|(row, t)| t.map(|n| (row, n)))
            .collect();
        MenuStep::Done(if picks.iter().all(|(_, n)| *n == 0) {
            Answer::Menu(picks.into_iter().map(|(row, _)| row).collect())
        } else {
            Answer::MenuCounts(picks)
        })
    }
}

/// C `pmatchi`: `*` any run, `?` any one character, case ignored.
fn glob_ignoring_case(pattern: &str, text: &str) -> bool {
    fn go(p: &[char], t: &[char]) -> bool {
        match p.split_first() {
            None => t.is_empty(),
            Some(('*', rest)) => (0..=t.len()).any(|skip| go(rest, &t[skip..])),
            Some((c, rest)) => {
                t.first().is_some_and(|x| *c == '?' || *c == *x) && go(rest, &t[1..])
            }
        }
    }
    let lower = |s: &str| s.chars().flat_map(char::to_lowercase).collect::<Vec<_>>();
    go(&lower(pattern), &lower(text))
}

#[cfg(test)]
#[path = "window_tests.rs"]
mod tests;
