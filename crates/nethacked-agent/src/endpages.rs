//! The pages behind the DYWYPI questions (C `end.c disclose`): final
//! enlightenment, vanquished and genocided species, conduct and the dungeon
//! overview, each as C words it in its final (past tense) form.

use nethacked_data::get_pantheon_for_role;
use nethacked_data::roles::race_stats;
use nethacked_i18n::{an, makeplural, t_align, t_monster, Messages};
use nethacked_sim::progress::newuexp;
use nethacked_sim::{attr_text, Attr, EndHow, GameEnd, GameEvent, SimulationWorld};
use nethacked_types::{Alignment, Locale};

use crate::rip::{dnum, hero_name};
use crate::save::Greeting;

/// C `insight.c attrval`: the status line's text, but 18/** is "18/100".
fn attrval(a: Attr, value: i32) -> String {
    attr_text(a, value).replace("18/**", "18/100")
}

// C: insight.c one_characteristic (final, which shows the innate values
// unless polymorphed; the sim has no polymorph)
fn characteristic(w: &SimulationWorld, a: Attr) -> String {
    let i = a.index();
    let (current, base) = (w.acurr(a), w.progress.attr_base[i]);
    let (peak, limit) = (w.progress.attr_max[i], race_stats(w.hero_race).attr_max[i]);
    let text = |v| attrval(a, v);
    Messages::enl_attr_value(
        &text(current),
        (current != base).then(|| text(base)).as_deref(),
        (base != peak).then(|| text(peak)).as_deref(),
        (&text(limit), current > limit),
        w.locale,
    )
}

fn hero_align(w: &SimulationWorld) -> Alignment {
    let hero = w.arena.actors.get(w.player_id);
    hero.map_or(Alignment::Neutral, |p| p.alignment)
}

fn align_word(a: Alignment, loc: Locale) -> String {
    t_align(a, loc).to_lowercase()
}

// C: insight.c background_enlightenment (final; no rank title, handedness
// or the hour kept from the moment of the end)
fn background(w: &SimulationWorld, end: &GameEnd) -> Vec<String> {
    let loc = w.locale;
    let g = Greeting::of(w);
    let level = w.arena.actors.get(w.player_id).map_or(1, |p| p.level);
    let mut out = vec![Messages::enl_hero(level, &g.race, &g.role, loc)];
    if let Some(role) = w.role_id {
        let p = get_pantheon_for_role(role);
        let gods = [
            (Alignment::Lawful, p.lawful.name),
            (Alignment::Neutral, p.neutral.name),
            (Alignment::Chaotic, p.chaotic.name),
        ];
        let own = hero_align(w);
        let god = gods
            .iter()
            .find(|(a, _)| *a == own)
            .map_or("", |(_, n)| n.as_str());
        out.push(Messages::enl_mission(&align_word(own, loc), god, loc));
        let others: Vec<(String, String)> = gods
            .iter()
            .filter(|(a, _)| *a != own)
            .map(|(a, n)| (n.clone(), align_word(*a, loc)))
            .collect();
        if let [a, b] = others.as_slice() {
            out.push(Messages::enl_opposed((&a.0, &a.1), (&b.0, &b.1), loc));
        }
    }
    let dungeon = Messages::dungeon_name(dnum(w.current_branch), loc);
    out.push(Messages::enl_location(dungeon, w.shown_level(), loc));
    out.push(Messages::enl_turns(end.turn, loc));
    if w.midnight() || w.night() {
        out.push(Messages::enl_night(w.midnight(), loc));
    }
    if w.clock.full_moon() || w.clock.new_moon() {
        out.push(Messages::enl_moon(w.clock.full_moon(), loc));
    }
    if w.clock.friday13 {
        out.push(Messages::enl_friday13(end.how >= EndHow::Panicked, loc));
    }
    let exp = w.progress.exp;
    let missing = (level < 30).then(|| newuexp(level) as i64 - exp as i64);
    out.push(Messages::enl_experience(exp, level, missing, loc));
    out
}

// C: insight.c enlightenment (final mode: background, basics and
// characteristics; the status and attribute sections are not modelled)
pub(crate) fn attributes_page(w: &SimulationWorld, end: &GameEnd) -> Vec<String> {
    let loc = w.locale;
    let g = Greeting::of(w);
    let hero = w.arena.actors.get(w.player_id);
    let (hp, max_hp, ac) = hero.map_or((0, 0, 10), |p| (p.hp, p.max_hp, p.ac));
    let mut out = vec![
        Messages::attributes_title(&hero_name(w), &g.role, loc),
        String::new(),
    ];
    out.push(Messages::enl_section("background", loc).into());
    out.extend(background(w, end));
    out.extend([String::new(), Messages::enl_section("basics", loc).into()]);
    out.push(Messages::enl_points(hp, max_hp, false, loc));
    out.push(Messages::enl_points(
        w.player_pw,
        w.player_max_pw,
        true,
        loc,
    ));
    out.extend(Messages::enl_ac_gold(
        ac,
        w.player_gold,
        w.hidden_gold(true),
        loc,
    ));
    out.extend([String::new(), Messages::enl_section("final", loc).into()]);
    let order = [
        Attr::Str,
        Attr::Dex,
        Attr::Con,
        Attr::Int,
        Attr::Wis,
        Attr::Cha,
    ];
    for (i, a) in order.into_iter().enumerate() {
        out.push(Messages::enl_attribute(i, &characteristic(w, a), loc));
    }
    out
}

/// C `vanqsort_cmp` for `VANQ_MLVL_MNDX` (the default): monster level high
/// to low, then `mons[]` order. `list` is in `mons[]` order.
fn by_level(w: &SimulationWorld, list: &mut [(String, u32)]) {
    let level = |n: &str| w.ruleset.monster(n).map_or(0, |d| d.level);
    list.sort_by_key(|(name, _)| std::cmp::Reverse(level(name)));
}

/// One line of C `list_vanquished`, with C's leading spaces.
fn vanquished_line(w: &SimulationWorld, name: &str, n: u32) -> String {
    let loc = w.locale;
    let def = w.ruleset.monster(name);
    let shown = t_monster(name, loc);
    let en = loc == Locale::En;
    let buf = if def.is_some_and(|d| d.is_unique) {
        let the = if en && !def.is_some_and(nethacked_data::mondata::type_is_pname) {
            "the "
        } else {
            ""
        };
        let times = if n > 1 {
            format!(" ({})", Messages::n_times(i64::from(n), loc))
        } else {
            String::new()
        };
        format!("{the}{shown}{times}")
    } else if n == 1 {
        if en {
            an(&shown)
        } else {
            shown
        }
    } else {
        let plural = if en { makeplural(&shown) } else { shown };
        format!("{n:3} {plural}")
    };
    let lower = buf.to_lowercase();
    let digit = buf.chars().nth(2).is_some_and(|c| c.is_ascii_digit());
    let pfx = if lower.starts_with("the ") {
        0
    } else if lower.starts_with("an ") {
        1
    } else if lower.starts_with("a ") {
        2
    } else if !digit {
        4
    } else {
        0
    };
    format!("{}{buf}", " ".repeat(pfx))
}

// C: insight.c list_vanquished (traditional order, no class headers)
pub(crate) fn vanquished_page(w: &SimulationWorld) -> Vec<String> {
    let mut list = w.vanquished();
    by_level(w, &mut list);
    let loc = w.locale;
    let mut out = vec![Messages::vanquished_title(loc).to_string(), String::new()];
    out.extend(list.iter().map(|(name, n)| vanquished_line(w, name, *n)));
    if list.len() > 1 {
        let total: u32 = list.iter().map(|(_, n)| n).sum();
        out.extend([
            String::new(),
            Messages::vanquished_total(i64::from(total), loc),
        ]);
    }
    out
}

/// The genocided species, as C lists them (`num_gone`, then by level).
pub(crate) fn genocided(w: &SimulationWorld) -> Vec<String> {
    let mut list: Vec<(String, u32)> = w
        .genocide_registry
        .genocided_species
        .iter()
        .map(|n| (n.clone(), 0))
        .collect();
    list.sort_by_key(|(name, _)| w.ruleset.monster(name).and_then(|d| d.id));
    by_level(w, &mut list);
    list.into_iter().map(|(name, _)| name).collect()
}

// C: insight.c list_genocided (no extinctions: the sim keeps no birth counts)
pub(crate) fn genocided_page(w: &SimulationWorld) -> Vec<String> {
    let loc = w.locale;
    let list = genocided(w);
    let mut out = vec![Messages::genocided_title(loc).to_string(), String::new()];
    for name in &list {
        let shown = t_monster(name, loc);
        let plural = if loc == Locale::En {
            makeplural(&shown)
        } else {
            shown
        };
        out.push(format!(" {plural}"));
    }
    let n = i64::try_from(list.len()).unwrap_or(0);
    out.extend([String::new(), Messages::genocided_total(n, loc)]);
    out
}

// C: insight.c show_conduct (final; only the conducts the sim tracks)
pub(crate) fn conduct_page(w: &SimulationWorld) -> Vec<String> {
    let loc = w.locale;
    let c = &w.conducts;
    let line = |k: &str| Messages::conduct_line(k, loc).to_string();
    let mut out = vec![line("title"), line("reroll")];
    let kept = [
        (c.vegan(), "food"),
        (c.atheist(), "atheist"),
        (c.pacifist(), "pacifist"),
        (c.illiterate(), "illiterate"),
    ];
    out.extend(kept.iter().filter(|(k, _)| *k).map(|(_, key)| line(key)));
    let genocides = w.genocide_registry.genocided_species.len();
    if genocides == 0 {
        out.push(line("genocideless"));
    } else {
        out.push(Messages::genocided_types(genocides as i64, loc));
    }
    let more = [
        (c.polypileless(), "polypileless"),
        (c.wishless(), "wishless"),
    ];
    out.extend(more.iter().filter(|(k, _)| *k).map(|(_, key)| line(key)));
    out
}

/// The overview as the engine tells it at the end of a game.
// C: end.c disclose, dump_everything
pub(crate) fn overview_page(w: &mut SimulationWorld, end: &GameEnd) -> Vec<String> {
    let why = if end.how >= EndHow::Panicked { 1 } else { 2 };
    let mut events = Vec::new();
    w.show_overview(why, end.how as i32, &mut events);
    lines_of_events(events)
}

/// The lines the engine said.
pub(crate) fn lines_of_events(events: Vec<GameEvent>) -> Vec<String> {
    let text = |e| match e {
        GameEvent::LogMessage { text } => Some(text),
        _ => None,
    };
    events.into_iter().filter_map(text).collect()
}
