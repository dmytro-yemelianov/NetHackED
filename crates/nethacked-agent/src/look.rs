//! The look commands: `:` (C `invent.c look_here`), `;` and `/` (C `pager.c
//! do_look`, `do_screen_description`, `lookat`). They pass no time, draw no
//! RNG and change nothing but the message ring.

// Every error is an Ask or a Refused reply, never the large Done.
#![allow(clippy::result_large_err)]
// Patterns match C's map symbol names (`cmap::S_pool`).
#![allow(non_upper_case_globals)]

use nethacked_data::symbols::cmap::*;
use nethacked_data::symbols::{MAP_SYMS, MONSTER_CLASS_SYMS, OBJECT_CLASS_SYMS};
use nethacked_i18n::{an, t_explain, Messages};
use nethacked_sim::SimulationWorld;
use nethacked_types::{Alignment, Coord, DoorState, ItemClass, Locale, Tile};

use crate::command::{refuse, Answer, MenuItem, MenuMode, Plan, Prompt, PromptKind, Reply};
use crate::getobj::Answers;
use crate::screen::{hero_form, screen_of, Cell, CellKind};
use crate::session::AgentSession;

/// C `flags.pile_limit` default: from this many objects on, a step names none.
const PILE_LIMIT: usize = 5;

impl AgentSession {
    /// What lies under the hero (C `invent.c look_here`, as `:` calls it).
    pub fn look_here(&self) -> Vec<String> {
        let w = self.world();
        let names = self
            .player_coord()
            .map_or(Vec::new(), |c| floor_names(w, c));
        let loc = w.locale;
        match names.len() {
            0 => vec![Messages::no_objects_here(loc).into()],
            1 => vec![Messages::you_see_here(&names[0], loc)],
            _ => std::iter::once(Messages::things_that_are_here(loc).into())
                .chain(names)
                .collect(),
        }
    }

    /// What the hero sees or remembers at `c` (C `pager.c` farlook:
    /// `do_screen_description` with `lookat`).
    pub fn farlook(&self, c: Coord) -> String {
        let w = self.world();
        let screen = screen_of(w);
        let Some(&cell) = screen.rows.get(c.y).and_then(|r| r.get(c.x)) else {
            return Messages::never_heard(w.locale).into();
        };
        let found = Explained::of(cell.ch, true);
        let detail = (found.found > 1 || found.need_to_look).then(|| lookat(w, c, cell));
        found.render(detail, w.locale)
    }

    /// What map symbol `symbol` can be (C `pager.c dowhatis`, by symbol).
    pub fn whatis(&self, symbol: char) -> Vec<String> {
        vec![Explained::of(symbol, false).render(None, self.world().locale)]
    }

    /// C `pickup.c check_here` after a step that moved the hero off `from`;
    /// its lines also go to the ring.
    pub(crate) fn check_here(&mut self, from: Option<Coord>) -> Vec<String> {
        let Some(here) = self
            .player_coord()
            .filter(|&c| Some(c) != from && from.is_some())
        else {
            return Vec::new();
        };
        let count = floor_names(self.world(), here).len();
        let lines = match count {
            0 => Vec::new(),
            n if n < PILE_LIMIT => self.look_here(),
            n => vec![Messages::objects_here(n, self.world().locale).into()],
        };
        for line in &lines {
            self.ring.push(line.clone());
        }
        lines
    }

    // C: pager.c doquickwhatis
    pub(crate) fn glance(&self, answers: &mut Answers) -> Result<Plan, Reply> {
        let c = ask_position("glance", false, self.world().locale, answers)?;
        Ok(Plan::Tell(vec![self.farlook(c)]))
    }

    // C: pager.c dowhatis
    pub(crate) fn what_is(&self, answers: &mut Answers) -> Result<Plan, Reply> {
        let loc = self.world().locale;
        let menu = || Prompt {
            id: "select_menu:whatis".into(),
            text: Messages::look_menu_title(loc).into(),
            kind: PromptKind::Menu {
                items: vec![
                    menu_item(Messages::look_on_map(loc), "/y"),
                    menu_item(Messages::look_by_symbol(loc), "?n"),
                ],
                mode: MenuMode::One,
            },
        };
        match answers.take() {
            None => Err(Reply::Ask(menu())),
            Some(Answer::Menu(picks)) if picks.as_slice() == [0] => {
                let c = ask_position("whatis", true, loc, answers)?;
                Ok(Plan::Tell(vec![self.farlook(c)]))
            }
            Some(Answer::Menu(picks)) if picks.as_slice() == [1] => {
                // A word is C's encyclopedia, not in M1: its first character.
                let symbol = ask_word(loc, answers)?;
                Ok(Plan::Tell(self.whatis(symbol)))
            }
            _ => Err(refuse("")),
        }
    }
}

fn menu_item(text: &str, keys: &str) -> MenuItem {
    MenuItem {
        text: text.into(),
        keys: keys.into(),
    }
}

// C: do_name.c getpos, after do_look's "Pick %s." / "Please move the cursor to %s."
fn ask_position(
    cmd: &str,
    verbose: bool,
    loc: Locale,
    answers: &mut Answers,
) -> Result<Coord, Reply> {
    match answers.take() {
        None => Err(Reply::Ask(Prompt {
            id: format!("getpos:{cmd}"),
            text: Messages::pick_location(verbose, loc).into(),
            kind: PromptKind::Position,
        })),
        Some(Answer::Position(c)) => Ok(*c),
        Some(_) => Err(refuse("")),
    }
}

// C: do_look getlin "Specify what? (type the word)", then mungspaces.
fn ask_word(loc: Locale, answers: &mut Answers) -> Result<char, Reply> {
    match answers.take() {
        None => Err(Reply::Ask(Prompt {
            id: "getlin:whatis".into(),
            text: Messages::specify_what(loc).into(),
            kind: PromptKind::Text,
        })),
        Some(Answer::Text(s)) if s == " " => Ok(' '),
        Some(Answer::Text(s)) => s.trim().chars().next().ok_or_else(|| refuse("")),
        Some(_) => Err(refuse("")),
    }
}

/// The objects at `c`, top first, as C `doname` names them.
fn floor_names(w: &SimulationWorld, c: Coord) -> Vec<String> {
    let ids = w.arena.items_at_floor(c);
    ids.iter()
        .rev()
        .filter_map(|&id| w.arena.items.get(id))
        .map(|item| Messages::floor_object(&item.name, item.quantity, w.locale))
        .collect()
}

/// C `pager.c lookat`: the name of what the screen shows at `c`.
fn lookat(w: &SimulationWorld, c: Coord, cell: Cell) -> String {
    let loc = w.locale;
    match cell.kind {
        CellKind::Hero => self_lookat(w),
        CellKind::Monster => monster_lookat(w, c),
        CellKind::Object => floor_names(w, c).into_iter().next().unwrap_or_default(),
        CellKind::Trap => trap_lookat(w, c),
        CellKind::Terrain => terrain_lookat(w, c),
        CellKind::Remembered => remembered_lookat(w, c, cell),
        CellKind::Blank => t_explain("unexplored area", loc),
    }
}

/// C `pager.c self_lookat`, without the race (not kept by the world).
fn self_lookat(w: &SimulationWorld) -> String {
    let hero = w.arena.actors.get(w.player_id);
    let name = hero.map_or("", |h| h.name.as_str());
    let form = hero_form(w).map_or(name, |d| d.name.as_str());
    Messages::called(form, name, w.locale)
}

/// C `pager.c look_at_monster`: "tame " or "peaceful ", then the name.
fn monster_lookat(w: &SimulationWorld, c: Coord) -> String {
    let Some(m) = w.actor_at(c).and_then(|id| w.arena.actors.get(id)) else {
        return String::new();
    };
    let name = w
        .ruleset
        .monster_for_actor(m)
        .map_or(m.name.as_str(), |d| d.name.as_str());
    Messages::monster_looked(name, m.is_tame, m.is_peaceful, w.locale)
}

/// C `pager.c trap_description`.
fn trap_lookat(w: &SimulationWorld, c: Coord) -> String {
    w.seen_trap_sym(c)
        .map_or_else(String::new, |s| t_explain(MAP_SYMS[s].explain, w.locale))
}

/// C `pager.c lookat` for a map symbol.
fn terrain_lookat(w: &SimulationWorld, c: Coord) -> String {
    let sym = w.terrain_sym(c);
    let en = match (sym, w.level.get_tile(c)) {
        (_, Tile::Altar { align }) => altar(*align, false),
        (_, Tile::HighAltar { align }) => altar(*align, true),
        (S_ndoor, Tile::Door { state, .. }) if *state == DoorState::Broken => "broken door",
        (S_pool, Tile::Moat) => "moat",
        (S_pool, _) => "pool of water",
        _ => MAP_SYMS[sym].explain,
    };
    t_explain(en, w.locale)
}

/// C `lookat` "%s %saltar" with `align_str`.
fn altar(align: Alignment, high: bool) -> &'static str {
    match (align, high) {
        (Alignment::Lawful, false) => "lawful altar",
        (Alignment::Neutral, false) => "neutral altar",
        (Alignment::Chaotic, false) => "chaotic altar",
        (Alignment::Unaligned, false) => "unaligned altar",
        (Alignment::Lawful, true) => "lawful high altar",
        (Alignment::Neutral, true) => "neutral high altar",
        (Alignment::Chaotic, true) => "chaotic high altar",
        (Alignment::Unaligned, true) => "unaligned high altar",
    }
}

/// A remembered cell: named only while it still shows what is remembered.
fn remembered_lookat(w: &SimulationWorld, c: Coord, cell: Cell) -> String {
    let glyph = Some((cell.ch, cell.color));
    if w.floor_object_glyphs().get(&c).copied() == glyph {
        floor_names(w, c).into_iter().next().unwrap_or_default()
    } else if w.trap_glyph(c) == glyph {
        trap_lookat(w, c)
    } else if Some(w.terrain_glyph(c)) == glyph {
        terrain_lookat(w, c)
    } else {
        String::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Article {
    Bare,
    A,
    The,
}

/// One explanation in C's list, with the article C gives it.
#[derive(Debug, Clone, Copy)]
struct Part {
    en: &'static str,
    article: Article,
}

impl Part {
    fn new(en: &'static str, article: Article) -> Self {
        Self { en, article }
    }

    fn text(self, loc: Locale) -> String {
        match (loc, self.article) {
            (Locale::En, Article::A) => an(self.en),
            (Locale::En, Article::The) => format!("the {}", self.en),
            _ => t_explain(self.en, loc),
        }
    }
}

/// C `do_screen_description`: what a symbol can be, in C's order.
struct Explained {
    sym: char,
    looked: bool,
    parts: Vec<Part>,
    /// The first match without its article (C `firstmatch`).
    first: &'static str,
    found: usize,
    need_to_look: bool,
    hit_trap: bool,
}

impl Explained {
    fn of(sym: char, looked: bool) -> Self {
        let mut e = Self {
            sym,
            looked,
            parts: Vec::new(),
            first: "",
            found: 0,
            need_to_look: false,
            hit_trap: false,
        };
        e.monsters();
        let venom = e.objects();
        if sym == 'I' {
            e.count(Part::new("remembered, unseen, creature", Article::A), "");
        }
        if looked && sym == ' ' {
            e.count(Part::new("dark part of a room", Article::The), "");
            e.count(Part::new("unexplored", Article::Bare), "");
        }
        e.map_symbols();
        if venom && e.found < 2 {
            let venom = OBJECT_CLASS_SYMS
                .iter()
                .find(|o| o.class == ItemClass::Venom);
            let explain = venom.map_or("", |o| o.explain);
            e.count(Part::new(explain, Article::A), "");
        }
        e
    }

    /// C's first match, or `append_str` unless the text is already there;
    /// adds what it added to `found`.
    fn count(&mut self, part: Part, first: &'static str) {
        self.found += self.add(part, first);
    }

    fn add(&mut self, part: Part, first: &'static str) -> usize {
        if self.parts.is_empty() {
            self.first = if first.is_empty() { part.en } else { first };
            self.parts.push(part);
            return 1;
        }
        let new = part.text(Locale::En).to_lowercase();
        if self.english().to_lowercase().contains(&new) {
            return 0;
        }
        self.parts.push(part);
        1
    }

    fn english(&self) -> String {
        let texts: Vec<String> = self.parts.iter().map(|p| p.text(Locale::En)).collect();
        texts.join(" or ")
    }

    fn monsters(&mut self) {
        let sym = self.sym;
        let classes = MONSTER_CLASS_SYMS.iter().filter(|m| m.class != "invisible");
        for m in classes.filter(|m| m.symbol == sym && !m.explain.is_empty()) {
            self.need_to_look = true;
            self.count(Part::new(m.explain, Article::A), "");
        }
    }

    /// Object classes after C's `ILLEGAL_OBJECT`; the rock class is the
    /// boulder (statues show as monsters). True if venom was skipped on the
    /// map: C adds it back at the end if little else fits.
    fn objects(&mut self) -> bool {
        let (sym, mut venom) = (self.sym, false);
        for o in OBJECT_CLASS_SYMS.iter().skip(1).filter(|o| o.symbol == sym) {
            self.need_to_look = true;
            match o.class {
                ItemClass::Venom if self.looked => venom = true,
                ItemClass::Rock => self.count(Part::new("boulder", Article::A), ""),
                _ => self.count(Part::new(o.explain, Article::A), ""),
            }
        }
        venom
    }

    fn map_symbols(&mut self) {
        for i in 0..MAP_SYMS.len() {
            // C does water, then lava, then wall of lava.
            let alt = match i {
                S_lava => S_water,
                S_lavawall => S_lava,
                S_water => S_lavawall,
                _ => i,
            };
            let x = MAP_SYMS[alt].explain;
            if x.is_empty() || MAP_SYMS[alt].symbol != self.sym {
                continue;
            }
            let article = if x.contains(" of a room") {
                Article::The
            } else if alt == S_stone || x == "air" || x == "land" {
                Article::Bare
            } else {
                Article::A
            };
            self.found = self.cmap_descr(alt, false, article, x);
            if alt == S_pool {
                self.cmap_descr(alt, true, Article::A, "moat");
                self.need_to_look = true;
            }
            let look = [S_altar, S_engroom, S_engrcorr, S_grave].contains(&alt);
            self.need_to_look |= look || is_trap(alt);
        }
    }

    // C: pager.c add_cmap_descr
    fn cmap_descr(&mut self, idx: usize, moat: bool, article: Article, x: &'static str) -> usize {
        let (x, article) = self.water_name(idx, moat, article, x);
        let trap = is_trap(idx) && idx != S_vibrating_square;
        if self.found == 0 {
            let part = if trap {
                Part::new("trap", Article::A)
            } else {
                Part::new(x, article)
            };
            self.hit_trap |= trap;
            self.add(part, x);
            return 1;
        }
        let drawbridge = (S_vodbridge..=S_hcdbridge).contains(&idx);
        if (self.hit_trap && is_trap(idx))
            || (self.found >= 3 && drawbridge)
            || idx == S_vibrating_square
        {
            return self.found;
        }
        let found = self.found + self.add(Part::new(x, article), x);
        self.hit_trap |= trap;
        found
    }

    /// `add_cmap_descr`'s names of water, lava and ice: C's `waterbody_name`
    /// on the map, shortened and bare; `defsyms[]` "water" by symbol.
    fn water_name(
        &self,
        idx: usize,
        moat: bool,
        article: Article,
        x: &'static str,
    ) -> (&'static str, Article) {
        if !self.looked {
            let x = match (x, idx) {
                ("water", S_pool) => "pool of water",
                ("water", S_water) => "wall of water",
                _ => x,
            };
            return (x, article);
        }
        let x = match idx {
            S_pool if moat => "moat",
            S_pool => "pool",
            S_water => "wall of water",
            S_lava => "lava",
            S_lavawall => "wall of lava",
            S_ice => "ice",
            _ => return (x, article),
        };
        (x, Article::Bare)
    }

    /// C `do_look`'s line: the symbol, eight spaces, the list (or "can be
    /// many things"), then `detail` (what `lookat` names, else the first
    /// match) in parentheses.
    fn render(&self, detail: Option<String>, loc: Locale) -> String {
        if self.found == 0 {
            return Messages::never_heard(loc).into();
        }
        let body = if self.found > 4 {
            Messages::many_things(loc).to_string()
        } else {
            let texts: Vec<String> = self.parts.iter().map(|p| p.text(loc)).collect();
            texts.join(Messages::look_or(loc))
        };
        let mut line = format!("{}        {body}", self.sym);
        let first = || t_explain(self.first, loc);
        match detail.map(|d| if d.is_empty() { first() } else { d }) {
            Some(d) if !d.is_empty() => line.push_str(&format!(" ({d})")),
            _ => {}
        }
        line
    }
}

/// C `is_cmap_trap`.
fn is_trap(idx: usize) -> bool {
    (S_arrow_trap..=S_trapped_chest).contains(&idx)
}
