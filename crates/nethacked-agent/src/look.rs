//! The look commands `;` and `/` (C `pager.c do_look`,
//! `do_screen_description`, `lookat`); `:` is in [`crate::here`]. They pass
//! no time. A far look at an object draws as C does: the map may show a type
//! that no object there has, and C makes one for its name. What a client shows
//! without a command, as under its cursor, is [`AgentSession::farlook`], which
//! draws nothing.

// Every error is an Ask or a Refused reply, never the large Done.
#![allow(clippy::result_large_err)]
// Patterns match C's map symbol names (`cmap::S_pool`).
#![allow(non_upper_case_globals)]

use nethacked_arena::MApType;
use nethacked_data::symbols::cmap::*;
use nethacked_data::symbols::{MAP_SYMS, MONSTER_CLASS_SYMS, OBJECT_CLASS_SYMS};
use nethacked_dungeon::Posed;
use nethacked_i18n::{an, t_explain, Messages};
use nethacked_sim::question::{ItemsAsk, PendingQuestion};
use nethacked_sim::SimulationWorld;
use nethacked_types::{Alignment, Coord, ItemClass, Locale};

use crate::command::{refuse, Answer, MenuMode, Plan, Prompt, PromptKind, Reply};
use crate::getobj::Answers;
use crate::menus::{line, MenuAsk};
use crate::screen::{hero_form, screen_of, Cell, CellKind};
use crate::session::AgentSession;

impl AgentSession {
    /// The line that `;` would say of `c`, for a client that shows what is
    /// under its cursor. It looks in a copy of the game: nothing is drawn and
    /// the hero learns nothing.
    pub fn farlook(&self, c: Coord) -> String {
        screen_description(&mut self.world().clone(), c)
    }

    /// What map symbol `symbol` can be (C `pager.c dowhatis`, by symbol).
    pub fn whatis(&self, symbol: char) -> Vec<String> {
        vec![Explained::of(self.world(), symbol, false).render(None, self.world().locale)]
    }

    /// Where the cursor of the `getpos` prompt `prompt_id` starts: for travel
    /// the goal still cached (C `iflags.travelcc`), for a polearm or a hook
    /// the square the engine chose, else the hero.
    // C: cmd.c dotravel, apply.c use_pole, use_grapple
    pub fn cursor_start(&self, prompt_id: &str) -> Coord {
        if let ("question:answer", Some(PendingQuestion::Position(q))) =
            (prompt_id, &self.world().pending)
        {
            return q.from;
        }
        if let ("question:answer", Some(PendingQuestion::Items(q))) =
            (prompt_id, &self.world().pending)
        {
            if let ItemsAsk::PoleWhere { from, .. } | ItemsAsk::GrappleWhere { from, .. } = q.ask {
                return from;
            }
        }
        let (x, y) = self.world().move_ctx.travelcc;
        let cached = prompt_id == "getpos:travel" && x > 0; // C isok: x >= 1
        let hero = || self.player_coord().unwrap_or(Coord::new_unchecked(0, 0));
        if cached {
            Coord::new_unchecked(x as usize, y as usize)
        } else {
            hero()
        }
    }

    // C: pager.c doquickwhatis
    pub(crate) fn glance(&mut self, answers: &mut Answers) -> Result<Plan, Reply> {
        let text = Messages::pick_location(false, self.world().locale);
        let c = ask_position("glance", text, answers)?;
        Ok(Plan::Tell(vec![screen_description(self.world_mut(), c)]))
    }

    // C: pager.c dowhatis
    pub(crate) fn what_is(&mut self, answers: &mut Answers) -> Result<Plan, Reply> {
        let loc = self.world().locale;
        let ask = MenuAsk {
            id: "whatis",
            title: Messages::look_menu_title(loc).into(),
            how: MenuMode::One,
        };
        let rows = vec![
            (Some('/'), line(Messages::look_on_map(loc), "/y")),
            (Some('?'), line(Messages::look_by_symbol(loc), "?n")),
        ];
        let picked = ask.select(rows, answers)?.unwrap_or_default();
        match picked.first() {
            None => Err(refuse("")),
            Some(('/', _)) => {
                let c = ask_position("whatis", Messages::pick_location(true, loc), answers)?;
                Ok(Plan::Tell(vec![screen_description(self.world_mut(), c)]))
            }
            Some(_) => {
                // A word is C's encyclopedia, not in M1: its first character.
                let symbol = ask_word(loc, answers)?;
                Ok(Plan::Tell(self.whatis(symbol)))
            }
        }
    }
}

/// A place on the map; `text` says which. Anything else ends the command.
// C: getpos.c getpos
pub(crate) fn ask_position(cmd: &str, text: &str, answers: &mut Answers) -> Result<Coord, Reply> {
    match answers.take() {
        None => Err(Reply::Ask(Prompt {
            id: format!("getpos:{cmd}"),
            text: text.into(),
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

/// The objects under the hero at `c`, top first, as `look_here` names them:
/// `doname`, which observes each (C `invent.c look_here`).
pub(crate) fn floor_names(w: &mut SimulationWorld, c: Coord) -> Vec<String> {
    let ids = w.arena.items_at_floor(c);
    ids.iter().map(|&id| w.doname_observe(id)).collect()
}

/// What the hero sees or remembers at `c`. `lookat` may draw and may observe
/// an object, as the player's own look does.
// C: part of `do_screen_description` (pager.c), looked
fn screen_description(w: &mut SimulationWorld, c: Coord) -> String {
    let screen = screen_of(w);
    let Some(&cell) = screen.rows.get(c.y).and_then(|r| r.get(c.x)) else {
        return Messages::never_heard(w.locale).into();
    };
    // the map has the true symbols (M8); the look has the glyph she sees
    let sees = w.hallucination().then(|| w.object_symbol_at(c)).flatten();
    let found = Explained::of(w, sees.unwrap_or(cell.ch), true);
    let detail = (found.found > 1 || found.need_to_look).then(|| lookat(w, c, cell));
    found.render(detail, w.locale)
}

/// C `pager.c lookat`: the name of what the screen shows at `c`, and how the
/// hero perceives a monster there (C `monbuf`). A monster, the mark `I` and
/// a warning are the engine's ([`SimulationWorld::lookat_creature`]).
fn lookat(w: &mut SimulationWorld, c: Coord, cell: Cell) -> (String, String) {
    if cell.kind != CellKind::Hero {
        if let Some(looked) = w.lookat_creature(c) {
            return looked;
        }
    }
    let loc = w.locale;
    let text = match cell.kind {
        CellKind::Hero => self_lookat(w),
        // the interior of an engulfer is `lookat_creature`'s; a ray is never in the map
        CellKind::Monster | CellKind::Warning | CellKind::Swallow | CellKind::Zap => String::new(),
        CellKind::Object => w.look_at_object(c).unwrap_or_default(),
        CellKind::Trap => w.trap_lookat(c),
        CellKind::Terrain => (w.cloud_lookat(c))
            .or_else(|| mimic_terrain(w, c))
            .unwrap_or_else(|| w.terrain_lookat(c)),
        CellKind::Remembered => remembered_lookat(w, c, cell),
        CellKind::Blank => t_explain("unexplored area", loc),
    };
    (text, String::new())
}

/// C `pager.c lookat` for the map symbol a mimic shows at `c`, in sight or
/// remembered; an altar has the god of `altarmask_at`.
fn mimic_terrain(w: &SimulationWorld, c: Coord) -> Option<String> {
    let mon = w.actor_at(c)?;
    let (ap, sym) = w.disguise_shown(mon)?;
    let sym = (ap == MApType::Furniture).then_some(sym as usize)?;
    let en = match sym {
        S_altar => {
            let (align, high) = w.mimic_altar(mon);
            altar(align, high)
        }
        _ => MAP_SYMS.get(sym)?.explain,
    };
    Some(t_explain(en, w.locale))
}

/// C `pager.c self_lookat`, without the race (not kept by the world).
pub(crate) fn self_lookat(w: &SimulationWorld) -> String {
    let hero = w.arena.actors.get(w.player_id);
    let name = hero.map_or("", |h| h.name.as_str());
    let form = hero_form(w).map_or(name, |d| d.name.as_str());
    Messages::called(form, name, w.locale)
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
fn remembered_lookat(w: &mut SimulationWorld, c: Coord, cell: Cell) -> String {
    // the memory keeps the colour that the Rogue level does not show
    let memory = w.level.memory.get(&c).copied();
    let glyph = memory.filter(|g| g.0 == cell.ch);
    if let Some(object) = w.look_at_object(c) {
        object
    } else if let Some(furniture) = mimic_terrain(w, c) {
        furniture
    } else if w.marks_a_trapped_place(c) {
        w.trap_lookat(c)
    } else if matches!(w.level.posed.get(&c), Some(Posed::Furniture(_))) {
        w.terrain_lookat(c) // furniture that a mimic left
    } else if w.trap_glyph(c) == glyph {
        w.trap_lookat(c)
    } else if Some(w.terrain_glyph(c)) == glyph {
        w.terrain_lookat(c)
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
    fn of(w: &SimulationWorld, sym: char, looked: bool) -> Self {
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
        let venom = e.objects(w);
        if sym == 'I' {
            e.count(Part::new("remembered, unseen, creature", Article::A), "");
        }
        if looked && sym == ' ' {
            e.count(Part::new("dark part of a room", Article::The), "");
            e.count(Part::new("unexplored", Article::Bare), "");
        }
        e.map_symbols(w);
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
    fn objects(&mut self, w: &SimulationWorld) -> bool {
        let (sym, looked, mut venom) = (self.sym, self.looked, false);
        // C: the level's symbols for a square, the default ones for a typed one
        let shown = OBJECT_CLASS_SYMS.iter().skip(1);
        for o in shown.filter(|o| match looked {
            true => w.class_symbol(o.class) == sym,
            false => o.symbol == sym,
        }) {
            self.need_to_look = true;
            match o.class {
                ItemClass::Venom if self.looked => venom = true,
                ItemClass::Rock => self.count(Part::new("boulder", Article::A), ""),
                _ => self.count(Part::new(o.explain, Article::A), ""),
            }
        }
        venom
    }

    fn map_symbols(&mut self, w: &SimulationWorld) {
        for i in 0..MAP_SYMS.len() {
            // C does water, then lava, then wall of lava.
            let alt = match i {
                S_lava => S_water,
                S_lavawall => S_lava,
                S_water => S_lavawall,
                _ => i,
            };
            let x = MAP_SYMS[alt].explain;
            let symbol = match self.looked {
                true => w.cmap_glyph(alt).0,
                false => MAP_SYMS[alt].symbol,
            };
            if x.is_empty() || symbol != self.sym {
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
    /// match) in parentheses, and how the hero perceives a monster.
    fn render(&self, detail: Option<(String, String)>, loc: Locale) -> String {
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
        let Some((text, seen)) = detail else {
            return line;
        };
        let text = if text.is_empty() {
            t_explain(self.first, loc)
        } else {
            text
        };
        if !text.is_empty() {
            line.push_str(&format!(" ({text})"));
        }
        if !seen.is_empty() {
            line.push_str(&Messages::seen_note(&seen, loc));
        }
        line
    }
}

/// C `is_cmap_trap`.
fn is_trap(idx: usize) -> bool {
    (S_arrow_trap..=S_trapped_chest).contains(&idx)
}
