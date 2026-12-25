//! The status lines (C `botl.c do_statusline1`, `do_statusline2`): the
//! classic two lines and the fields they show.
//!
//! Gaps: a polymorphed hero keeps her own title, HP and `Xp` (C shows the
//! form's name, HP and `HD`); the quest's `Home n` and the endgame's plane
//! names show as `Dlvl`; `Deaf` waits for the core to track it. `FoodPois`,
//! `TermIll` and `Grab` are C's default conditions of the attacks (`Held` and
//! `UHold` are `opt_in` there, off).

use nethacked_core::nutrition::HungerState;
use nethacked_data::roles::role_stats;
use nethacked_data::Prop;
use nethacked_i18n::{t_align, t_monster, LevelPlace, Messages};
use nethacked_sim::{attr_text, Attr, SimulationWorld};
use nethacked_types::{Alignment, BranchId, Locale};
use serde::{Deserialize, Serialize};

use crate::rip::dnum;
use crate::session::AgentSession;

/// The hero's status, as C's status lines show it; texts are localized.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Status {
    /// "Hero the Stripling" (C `do_statusline1`).
    pub title: String,
    /// `attr_text(a, acurr(a))`, indexed by `Attr::index()` (C `A_STR`..`A_CHA`).
    pub attrs: [String; 6],
    pub align: String,
    /// "Dlvl:1" (C `describe_level`).
    pub dlvl: String,
    pub gold: i64,
    pub hp: i32,
    pub hpmax: i32,
    pub pw: i32,
    pub pwmax: i32,
    pub ac: i32,
    pub xl: u32,
    /// C `mons[u.umonnum].mlevel` while she has another form: shown as
    /// "HD:" instead of "Xp:".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hd: Option<u32>,
    pub exp: i64,
    pub turn: u64,
    /// C `hu_stat[u.uhs]`; empty when not hungry.
    pub hunger: String,
    /// C `enc_stat[near_capacity()]`; empty when unencumbered.
    pub encumbrance: String,
    /// The other conditions C shows, in C's order (`Stone`, `Blind`, ...).
    pub conditions: Vec<String>,
}

/// The columns of the first line, C's `COLNO` terminal.
const LINE_WIDTH: usize = 80;

/// C `BOTL_NSIZ`: the longest name the first line shows.
const BOTL_NSIZ: usize = 16;

impl AgentSession {
    /// The hero's status (C `botl.c`).
    pub fn status(&self) -> Status {
        status_of(self.world())
    }

    /// C's classic two status lines, fitted to `width` columns: `show_time`
    /// is C's `time` option (`T:`), `show_exp` its `showexp` (`Xp:1/0`).
    pub fn status_lines(&self, width: usize, show_time: bool, show_exp: bool) -> [String; 2] {
        lines_of(self.world(), width, show_time, show_exp)
    }
}

pub(crate) fn status_of(w: &SimulationWorld) -> Status {
    let loc = w.locale;
    let hero = w.arena.actors.get(w.player_id);
    let (hp, hpmax, ac, xl) = hero.map_or((0, 0, 10, 1), |p| (p.hp, p.max_hp, p.ac, p.level));
    let align = hero.map_or(Alignment::Neutral, |p| p.alignment);
    let (fatal, others) = conditions(w);
    let word = |c| Messages::status_condition(c, loc).to_string();
    Status {
        title: title(w),
        attrs: Attr::ALL.map(|a| attr_text(a, w.acurr(a))),
        align: t_align(align, loc).into(),
        dlvl: describe_level(w).trim_end().into(),
        gold: i64::from(w.player_gold),
        hp: i32::try_from(hp).unwrap_or(i32::MAX),
        hpmax: i32::try_from(hpmax).unwrap_or(i32::MAX),
        pw: i32::try_from(w.player_pw).unwrap_or(i32::MAX),
        pwmax: i32::try_from(w.player_max_pw).unwrap_or(i32::MAX),
        ac,
        xl,
        hd: w.form_shown().map(|(_, level)| level),
        exp: i64::try_from(w.progress.exp).unwrap_or(i64::MAX),
        turn: w.scheduler.turn,
        hunger: hunger(w).map_or_else(String::new, word),
        encumbrance: encumbrance(w).map_or_else(String::new, word),
        conditions: fatal.into_iter().chain(others).map(word).collect(),
    }
}

// C: botl.c do_statusline1, do_statusline2. Trailing blanks are dropped (the
// tty clears to the end of the line), then each line is cut to `width`.
pub(crate) fn lines_of(w: &SimulationWorld, width: usize, time: bool, exp: bool) -> [String; 2] {
    let s = status_of(w);
    [line1(w, &s), line2(w, &s, width, time, exp)].map(|line| cut(&line, width))
}

/// C pads the title to `mrank_sz + 15`; the labels of a language longer than
/// C's make the line pass 80 columns (`LINE_WIDTH`), so the pad gives way first (F90), never
/// below the title and its two blanks.
// C: botl.c do_statusline1
fn line1(w: &SimulationWorld, s: &Status) -> String {
    let loc = w.locale;
    let mut line = format!("{}  ", s.title);
    let label = |c| Messages::status_label(c, loc);
    let at = |a: Attr| &s.attrs[a.index()];
    let attrs = [
        ("St", Attr::Str),
        ("Dx", Attr::Dex),
        ("Co", Attr::Con),
        ("In", Attr::Int),
        ("Wi", Attr::Wis),
        ("Ch", Attr::Cha),
    ];
    let attrs = attrs.map(|(c, a)| format!("{}:{}", label(c), at(a)));
    let tail = format!("{}  {}", attrs.join(" "), s.align);
    let room = LINE_WIDTH.saturating_sub(tail.chars().count());
    let pad = (max_rank_len(w, loc) + 15).min(room);
    while line.chars().count() < pad {
        line.push(' ');
    }
    format!("{line}{tail}")
}

// C: botl.c do_statusline2 (no `showvers`; the gold symbol is `$`)
fn line2(w: &SimulationWorld, s: &Status, width: usize, time: bool, exp: bool) -> String {
    let label = |c| Messages::status_label(c, w.locale);
    let dloc = format!("{} $:{:<2}", describe_level(w), s.gold.clamp(0, 999_999));
    let (hp, pw) = (s.hp.min(9999), s.pw.min(9999));
    let (hpmax, pwmax) = (s.hpmax.min(9999), s.pwmax.min(9999));
    let (hp_l, pw_l, ac_l) = (label("HP"), label("Pw"), label("AC"));
    let hlth = format!(
        "{hp_l}:{hp}({hpmax}) {pw_l}:{pw}({pwmax}) {ac_l}:{:<2}",
        s.ac
    );
    let expr = if let Some(hd) = s.hd {
        format!("{}:{hd}", label("HD"))
    } else if exp {
        format!("{}:{}/{}", label("Xp"), s.xl, s.exp)
    } else {
        format!("{}:{}", label("Xp"), s.xl)
    };
    let tmmv = if time {
        format!("{}:{}", label("T"), s.turn)
    } else {
        String::new()
    };
    let cond = condition_text(w, s);
    let len = |p: &str| p.chars().count();
    let (dln, hln, xln, tln, cln) = (len(&dloc), len(&hlth), len(&expr), len(&tmmv), len(&cond));
    if dln + 1 + hln + 1 + xln + 1 + tln + 1 + cln <= width {
        return format!("{dloc} {hlth} {expr} {tmmv} {cond}");
    }
    let line = if dln + 1 + hln + 1 + xln + 1 + cln <= width {
        format!("{dloc} {hlth} {expr} {cond} {tmmv}")
    } else if dln + 1 + hln + 1 + cln <= width {
        format!("{dloc} {hlth} {cond} {expr} {tmmv}")
    } else {
        format!("{hlth} {cond} {dloc} {expr} {tmmv}")
    };
    mungspaces(&line)
}

/// C's condition text: each word after a space, hunger padded as C's
/// `hu_stat[]` is.
fn condition_text(w: &SimulationWorld, s: &Status) -> String {
    let fatal = conditions(w).0.len();
    let mut text = String::new();
    for c in &s.conditions[..fatal] {
        text.push_str(&format!(" {c}"));
    }
    if !s.hunger.is_empty() {
        text.push_str(&format!(" {:<8}", s.hunger));
    }
    if !s.encumbrance.is_empty() {
        text.push_str(&format!(" {}", s.encumbrance));
    }
    for c in &s.conditions[fatal..] {
        text.push_str(&format!(" {c}"));
    }
    text
}

/// The conditions the core tracks, by C's word, in C's order: the fatal
/// ones (shown before hunger and burden) and the others.
pub(crate) fn conditions(w: &SimulationWorld) -> (Vec<&'static str>, Vec<&'static str>) {
    let a = &w.hero.afflictions;
    let t = &a.transient;
    let (blind, lev) = (w.blind(), w.levitation());
    let pick = |list: &[(bool, &'static str)]| {
        list.iter().filter(|(on, _)| *on).map(|(_, c)| *c).collect()
    };
    // C `Sick` with `u.usick_type`: SICK_VOMITABLE 1, SICK_NONVOMITABLE 2
    let sick = if w.uprop(Prop::Sick).intrinsic != 0 {
        w.plight.usick_type
    } else {
        0
    };
    let fatal = pick(&[
        (a.petrification.is_some(), "Stone"),
        (a.sliming.is_some(), "Slime"),
        (w.strangled(), "Strngl"),
        (sick & 1 != 0, "FoodPois"),
        (sick & 2 != 0, "TermIll"),
    ]);
    let others = pick(&[
        (blind, "Blind"),
        (w.stunned(), "Stun"),
        (t.confused > 0, "Conf"),
        (w.hallucination(), "Hallu"),
        (lev, "Lev"),
        (w.flying(), "Fly"),
        (w.hero.mount.is_some(), "Ride"),
        (grabbed(w), "Grab"),
    ]);
    (fatal, others)
}

/// C `botl.c bot` `bl_grab`: held, not engulfed, by a sea monster (`S_EEL`,
/// shown as `;`). A hero in a form that sticks holds, and is not grabbed.
fn grabbed(w: &SimulationWorld) -> bool {
    let holder = (w.plight.ustuck).filter(|_| !w.plight.uswallow && !w.hero_sticks());
    holder
        .and_then(|id| w.arena.actors.get(id))
        .and_then(|m| w.ruleset.monster_for_actor(m))
        .is_some_and(|d| d.glyph == ';')
}

/// C `hu_stat[u.uhs]`, unless not hungry.
fn hunger(w: &SimulationWorld) -> Option<&'static str> {
    Some(match w.hunger_state() {
        HungerState::Satiated => "Satiated",
        HungerState::Normal => return None,
        HungerState::Hungry => "Hungry",
        HungerState::Weak => "Weak",
        HungerState::Fainting => "Fainting",
        HungerState::Fainted => "Fainted",
        HungerState::Starved => "Starved",
    })
}

/// C `enc_stat[near_capacity()]`, unless unencumbered.
fn encumbrance(w: &SimulationWorld) -> Option<&'static str> {
    use nethacked_core::inventory::EncumbranceTier as E;
    Some(match w.hero_encumbrance() {
        E::Unencumbered => return None,
        E::Burdened => "Burdened",
        E::Stressed => "Stressed",
        E::Strained => "Strained",
        E::Overtaxed => "Overtaxed",
        E::Overloaded => "Overloaded",
    })
}

/// C `do_statusline1`: the name, its first letter upper-cased and cut to
/// `BOTL_NSIZ`, then the rank title.
fn title(w: &SimulationWorld) -> String {
    let hero = w.arena.actors.get(w.player_id);
    let name: String = hero
        .map_or("", |p| p.name.as_str())
        .chars()
        .take(BOTL_NSIZ)
        .collect();
    let mut chars = name.chars();
    let name = match chars.next() {
        Some(c) if c.is_ascii_lowercase() => c.to_ascii_uppercase().to_string() + chars.as_str(),
        _ => name,
    };
    let rank = match w.form_shown() {
        Some((form, _)) => capitalized(&t_monster(form, w.locale)),
        None => Messages::rank_title(w.rank(), w.locale),
    };
    Messages::status_title(&name, &rank, w.locale)
}

/// Each word with a capital, as C writes the form's name.
// C: botl.c do_statusline1
fn capitalized(name: &str) -> String {
    let word = |w: &str| {
        let mut chars = w.chars();
        let first = chars.next().map(|c| c.to_uppercase().to_string());
        first.unwrap_or_default() + chars.as_str()
    };
    name.split(' ').map(word).collect::<Vec<_>>().join(" ")
}

/// C `max_rank_sz`: the longest rank title of the hero's role, either gender.
fn max_rank_len(w: &SimulationWorld, loc: Locale) -> usize {
    let ranks = role_stats(w.role_name()).map_or(&[][..], |r| &r.ranks[..]);
    let titles = ranks
        .iter()
        .flat_map(|r| [Some(r.male), r.female])
        .flatten();
    let lens = titles.map(|t| Messages::rank_title(t, loc).chars().count());
    lens.max().unwrap_or(0)
}

/// C `describe_level(buf, 1)`: "Dlvl:%-2d", "Home %d" in the quest, the
/// element or the Astral Plane, Fort Ludios by its name.
// C: botl.c describe_level
fn describe_level(w: &SimulationWorld) -> String {
    let loc = w.locale;
    let depth = w.depth(w.u_uz());
    let place = match w.current_branch {
        BranchId::FortLudios => {
            LevelPlace::Knox(Messages::dungeon_name(dnum(w.current_branch), loc))
        }
        BranchId::Quest => LevelPlace::Home(w.shown_level(), None),
        BranchId::ElementalPlanes => LevelPlace::Plane { depth, short: true },
        BranchId::Tutorial => LevelPlace::Tutorial(depth),
        _ => LevelPlace::Level(depth, None),
    };
    Messages::status_level(place, loc)
}

/// C `hacklib.c mungspaces`: runs of blanks to one, none at either end.
fn mungspaces(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The line without trailing blanks, cut to `width` characters.
fn cut(line: &str, width: usize) -> String {
    let cut: String = line.chars().take(width).collect();
    cut.trim_end().to_string()
}
