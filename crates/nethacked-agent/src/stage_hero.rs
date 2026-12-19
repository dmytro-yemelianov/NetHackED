//! The hero's state in the `stage` action: held or engulfed by a staged
//! monster, stoning, sliming, illness.
//!
//! ```json
//! {"hero":{"held_by":0,"engulfed_by":1,"swallow_turns":5,
//!          "stoning":5,"slimed":10,"sick":{"turns":20,"kind":"food"}}}
//! ```
//!
//! `held_by` and `engulfed_by` index the staged `monsters` (a holder is next
//! to her; an engulfer is moved onto her square, as `gulpmu` does).
//! `swallow_turns` is C `u.uswldtim` (default 2, the least `gulpmu` gives).
//! `sick.kind` is `food` (`SICK_VOMITABLE`) or `illness`
//! (`SICK_NONVOMITABLE`). The states go through `make_stoned`, `make_slimed`
//! and `make_sick`, so the engine's timers run them.

use nethacked_sim::SimulationWorld;
use serde::Deserialize;

use crate::stage_monster::StageMonster;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StageHero {
    held_by: Option<usize>,
    engulfed_by: Option<usize>,
    swallow_turns: Option<u32>,
    stoning: Option<u32>,
    slimed: Option<u32>,
    sick: Option<StageSick>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageSick {
    turns: u32,
    kind: String,
}

/// C `SICK_VOMITABLE` and `SICK_NONVOMITABLE` (you.h:399).
fn sick_kind(s: &str) -> Result<i32, String> {
    match s {
        "food" => Ok(1),
        "illness" => Ok(2),
        o => Err(format!("unknown sick kind '{o}'")),
    }
}

/// Refuses a hero the world cannot be in.
pub(crate) fn check_hero(h: Option<&StageHero>, monsters: &[StageMonster]) -> Result<(), String> {
    let Some(h) = h else { return Ok(()) };
    if h.held_by.is_some() && h.engulfed_by.is_some() {
        return Err("the hero is held or engulfed, not both".into());
    }
    let index = |i: usize| {
        monsters
            .get(i)
            .ok_or_else(|| format!("no staged monster {i}"))
    };
    if let Some(i) = h.held_by {
        let m = index(i)?;
        if m.dx.abs().max(m.dy.abs()) != 1 {
            return Err("a monster that holds her is next to her".into());
        }
    }
    if let Some(i) = h.engulfed_by {
        index(i)?;
    }
    if let Some(s) = &h.sick {
        sick_kind(&s.kind)?;
    }
    Ok(())
}

/// The hero's state, once the monsters are placed (`placed[i]` is the
/// actor of `monsters[i]`).
pub(crate) fn apply_hero(
    w: &mut SimulationWorld,
    h: Option<&StageHero>,
    placed: &[nethacked_arena::ActorId],
) {
    let Some(h) = h else { return };
    let mut events = Vec::new();
    if let Some(&id) = h.held_by.and_then(|i| placed.get(i)) {
        w.set_ustuck(Some(id));
    }
    if let Some(&id) = h.engulfed_by.and_then(|i| placed.get(i)) {
        w.arena.actors[id].coord = w.hero_coord();
        w.set_ustuck(Some(id));
        w.plight.uswallow = true;
        w.plight.uswldtim = h.swallow_turns.unwrap_or(2);
        w.vision_recalc();
    }
    if let Some(t) = h.stoning {
        w.make_stoned(i64::from(t), None, 0, None, &mut events);
    }
    if let Some(t) = h.slimed {
        w.make_slimed(i64::from(t), None, &mut events);
    }
    if let Some(s) = &h.sick {
        let kind = sick_kind(&s.kind).unwrap_or(1);
        w.make_sick(i64::from(s.turns), None, false, kind, &mut events);
    }
}
