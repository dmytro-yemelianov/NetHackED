//! What lies under the hero: `:` and the check after a step (C `invent.c
//! look_here`, `dfeature_at`; `pickup.c check_here`; `engrave.c
//! read_engr_at`). They pass no time. An object they name is observed, as C's
//! `doname` observes it; what the hero sees as she walks, the top of each pile
//! near her, the engine observes (`u_on_newpos`, `see_nearby_objects`).
//!
//! Gas clouds (`visible_region_at`) are not in the core, and the core keeps
//! no "read" mark on engravings. A blind `:` passes no time here (C takes a
//! move).

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::engraving::EngravingMedium;
use nethacked_data::get_patron_deity;
use nethacked_data::mondata::digests;
use nethacked_i18n::{an, t_explain, Messages};
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::{Alignment, BranchId, Coord, DoorState, Tile};

use crate::command::Plan;
use crate::ending::game_over;
use crate::look::{floor_names, self_lookat, terrain_lookat, trap_lookat};
use crate::messages::step_messages;
use crate::session::AgentSession;

/// C `flags.pile_limit` default: from this many objects on, a step names none.
const PILE_LIMIT: usize = 5;

impl AgentSession {
    /// What lies under the hero (C `invent.c look_here`, as `:` calls it).
    ///
    /// Takes `&mut self`: C `look_here` names each object by `doname`,
    /// which makes it observed, and the engine form needs the world.
    pub fn look_here(&mut self) -> Vec<String> {
        self.look_here_felt().0
    }

    /// `:` (C `dolook`): the look, and a corpse it feels.
    pub(crate) fn look(&mut self) -> Plan {
        match self.look_here_felt() {
            (lines, events) if events.is_empty() => Plan::Tell(lines),
            (lines, events) => Plan::Felt(lines, events),
        }
    }

    /// [`Self::look_here`] with the events of a cockatrice corpse the hero
    /// feels for (C `feel_cockatrice`); their lines are in the look's.
    pub(crate) fn look_here_felt(&mut self) -> (Vec<String>, Vec<GameEvent>) {
        let here = self.player_coord();
        let w = self.world_mut();
        let mut events = Vec::new();
        let lines = match (w.engulfer(), here) {
            (Some(mon), _) => look_inside(w, mon, &mut events),
            (None, Some(here)) => look_here(w, here, 0, &mut events),
            (None, None) => vec![Messages::no_objects_here(w.locale).into()],
        };
        (lines, events)
    }

    /// C `pickup.c check_here` after a step that moved the hero off `from`.
    pub(crate) fn check_here(&mut self, from: Option<Coord>) -> Vec<String> {
        let Some(here) = self
            .player_coord()
            .filter(|&c| Some(c) != from && from.is_some())
        else {
            return Vec::new();
        };
        let w = self.world_mut();
        let mut events = Vec::new();
        let lines = match w.arena.items_at_floor(here).len() {
            0 => read_engr_at(w, here),
            count => look_here(w, here, count, &mut events),
        };
        self.last_events.append(&mut events);
        lines
    }
}

/// C `feel_cockatrice(otmp, FALSE)` from the look: its lines go after the
/// look's, its events to the step. True when the game ended.
fn feel(
    w: &mut SimulationWorld,
    obj: ItemId,
    lines: &mut Vec<String>,
    events: &mut Vec<GameEvent>,
) -> bool {
    let mut felt = Vec::new();
    w.feel_cockatrice(obj, false, &mut felt);
    lines.extend(step_messages(&felt, w.player_id, w.locale));
    events.append(&mut felt);
    game_over(w)
}

/// The first object of the pile at `here` that the hero feels to be a
/// cockatrice corpse (C `otmp->otyp == CORPSE && will_feel_cockatrice`).
fn felt_corpse(w: &SimulationWorld, here: Coord) -> Option<(usize, ItemId)> {
    let pile = w.arena.items_at_floor(here);
    pile.into_iter()
        .enumerate()
        .find(|&(_, id)| w.will_feel_cockatrice(id, false))
}

/// C `Blind`.
fn hero_blind(w: &SimulationWorld) -> bool {
    w.blind()
}

/// C `look_here(obj_cnt, 0)`; `obj_cnt` is 0 for `:`. With several objects C
/// shows a window (feature line, blank line, title, objects); here its lines
/// are messages and the blank line is left out.
fn look_here(
    w: &mut SimulationWorld,
    here: Coord,
    obj_cnt: usize,
    events: &mut Vec<GameEvent>,
) -> Vec<String> {
    let loc = w.locale;
    let blind = hero_blind(w);
    let skip_objects = obj_cnt >= PILE_LIMIT;
    let trap = trap_lookat(w, here);
    let mut lines = Vec::new();
    if !skip_objects && !trap.is_empty() {
        lines.push(Messages::there_is_here(&trap, loc));
    }
    let mut feature = dfeature_at(w, here);
    let had_feature = feature.is_some();
    if blind && !feel_floor(w, here, &mut feature, &mut lines) {
        return lines;
    }
    lines.extend(feature.as_deref().map(|f| Messages::there_is_here(f, loc)));
    let engraving = read_engr_at(w, here);
    // C lists nothing in lava or in water the hero is not under.
    let sunk = matches!(
        w.level.get_tile(here),
        Tile::Lava | Tile::Moat | Tile::Pool { frozen: false }
    );
    let count = w.arena.items_at_floor(here).len();
    if count == 0 || sunk {
        lines.extend(engraving);
        if !skip_objects && (blind || !had_feature) {
            lines.push(no_objects_here(blind, loc).into());
        }
    } else if skip_objects {
        lines.extend(engraving);
        lines.push(Messages::objects_here(obj_cnt, loc).into());
        if let Some((_, id)) = felt_corpse(w, here) {
            lines.push(felt_in_pile(w, id, obj_cnt));
            feel(w, id, &mut lines, events);
        }
    } else if count == 1 {
        // naming observes the object: only a line that is printed names one
        let name = floor_names(w, here).remove(0);
        lines.extend(engraving);
        lines.push(match blind {
            true => Messages::you_feel_here(&name, loc),
            false => Messages::you_see_here(&name, loc),
        });
        let id = w.arena.items_at_floor(here)[0];
        feel(w, id, &mut lines, events);
    } else {
        lines.push(things_here(blind, loc).into());
        if list_pile(w, here, &mut lines, events) {
            return lines;
        }
        lines.extend(engraving);
    }
    lines
}

/// C `look_here`'s window of a pile: the names, up to the corpse the hero
/// feels, which ends in "..." and is touched. True when the game ended.
fn list_pile(
    w: &mut SimulationWorld,
    here: Coord,
    lines: &mut Vec<String>,
    events: &mut Vec<GameEvent>,
) -> bool {
    let felt = felt_corpse(w, here);
    let ids = w.arena.items_at_floor(here);
    let n = felt.map_or(ids.len(), |(at, _)| at + 1);
    let mut names: Vec<String> = ids[..n].iter().map(|&id| w.doname_observe(id)).collect();
    if let Some(last) = names.last_mut().filter(|_| felt.is_some()) {
        last.push_str("...");
    }
    lines.extend(names);
    felt.is_some_and(|(_, id)| feel(w, id, lines, events))
}

/// C `look_here` of a pile too big to list, the corpse the hero feels in it
/// (invent.c:4267).
fn felt_in_pile(w: &SimulationWorld, id: ItemId, obj_cnt: usize) -> String {
    let article = nethacked_i18n::objnam::Cxn {
        article: true,
        ..Default::default()
    };
    let corpse = w.corpse_xname(id, "", article);
    let stack = w.arena.items[id].quantity > 1;
    let golem = w.u_poly_when_stoned();
    Messages::felt_cockatrice_in_pile(obj_cnt, stack, &corpse, golem, w.locale)
}

/// C `look_here` of a hero inside an engulfer: what is lying in it, and the
/// hero among its swallowed creatures (`display_minventory` with
/// `INCLUDE_HERO`); its lines are messages.
// C: invent.c look_here
fn look_inside(w: &mut SimulationWorld, mon: ActorId, events: &mut Vec<GameEvent>) -> Vec<String> {
    let (loc, blind) = (w.locale, hero_blind(w));
    let into = w.engulfer_stomach_name(mon);
    let mut lines = vec![Messages::look_around_inside(blind, &into, loc)];
    let minvent = w.minvent(mon);
    if minvent.is_empty() {
        lines.push(no_objects_here(blind, loc).into());
        return lines;
    }
    for &id in &minvent {
        if feel(w, id, &mut lines, events) {
            return lines;
        }
    }
    // not modelled: the class headings of display_minventory's menu (M7:
    // the look gives lines, not a menu)
    lines.push(Messages::engulfer_contents(&into, blind, loc));
    lines.extend(minvent.iter().map(|&id| w.doname_observe(id)));
    let ptr = w.ruleset.monster_for_actor(&w.arena.actors[mon]);
    lines.push(Messages::swallowed_creatures(ptr.is_some_and(digests), loc).into());
    lines.push(an(&self_lookat(w)));
    lines
}

/// C `look_here`, blind: the hero feels for the floor. `feature` is cleared
/// when the line already names it; false when the floor is out of reach.
/// The core has no air or water level (C "floating here").
fn feel_floor(
    w: &SimulationWorld,
    here: Coord,
    feature: &mut Option<String>,
    lines: &mut Vec<String>,
) -> bool {
    let loc = w.locale;
    let reach = w.can_reach_floor();
    match w.level.get_tile(here) {
        // C: dfeature starts "altar "; a high altar's does not.
        Tile::Altar { .. } => lines.push(Messages::try_to_feel_here(loc).into()),
        // C `force_decor` names the ice first.
        Tile::Pool { frozen: true } => {
            lines.extend(feature.take().map(|f| Messages::there_is_here(&f, loc)));
            lines.push(Messages::try_to_feel_on_it(loc).into());
        }
        tile => {
            let on = reach.then(|| w.surface(here));
            lines.push(Messages::try_to_feel(on, loc));
            // C: a dfeature equal to `surface`, the doorway, is not repeated.
            if matches!(
                tile,
                Tile::Door {
                    state: DoorState::NoDoor,
                    ..
                }
            ) {
                *feature = None;
            }
        }
    }
    if !reach {
        lines.push(Messages::cant_reach_it(loc).into());
    }
    reach
}

/// C `look_here` "You %s no objects here." with "see" or "feel".
fn no_objects_here(blind: bool, loc: nethacked_types::Locale) -> &'static str {
    match blind {
        true => Messages::feel_no_objects_here(loc),
        false => Messages::no_objects_here(loc),
    }
}

/// C `look_here` window title: "Things that %s here:" with "are" or "you feel".
fn things_here(blind: bool, loc: nethacked_types::Locale) -> &'static str {
    match blind {
        true => Messages::things_you_feel_here(loc),
        false => Messages::things_that_are_here(loc),
    }
}

/// C `invent.c dfeature_at`: the dungeon feature worth naming at `c`.
fn dfeature_at(w: &SimulationWorld, c: Coord) -> Option<String> {
    match w.level.get_tile(c) {
        Tile::Altar { align } => Some(altar_to(w, c, *align, false)),
        Tile::HighAltar { align } => Some(altar_to(w, c, *align, true)),
        Tile::Stairs { up } | Tile::BranchStairs { up, .. } => Some(stairs_description(w, *up)),
        // C `is_pool` names a moat "pool of water" too.
        Tile::Moat => Some(t_explain("pool of water", w.locale)),
        Tile::Door { .. } | Tile::Drawbridge { .. } | Tile::Pool { .. } | Tile::Lava => {
            Some(terrain_lookat(w, c))
        }
        _ => None,
    }
}

/// C `dfeature_at` of an altar, with `a_gname`.
fn altar_to(w: &SimulationWorld, c: Coord, align: Alignment, high: bool) -> String {
    let god = match (align, w.role_id) {
        (Alignment::Unaligned, _) => "Moloch".to_string(),
        (_, Some(role)) => get_patron_deity(role, align).name,
        // A save that lost its role: the farlook name.
        (_, None) => return terrain_lookat(w, c),
    };
    Messages::altar_to(&god, align, high, w.locale)
}

/// C `stairs.c stairs_description(.., TRUE)`. The core keeps no traversal,
/// so no stairs are "to level N" or a known branch except the first level's
/// up stairs, which C marks traversed.
fn stairs_description(w: &SimulationWorld, up: bool) -> String {
    let loc = w.locale;
    if up && w.depth == 1 && w.current_branch == BranchId::DungeonsOfDoom {
        return Messages::stairs_out_of_dungeon(loc).into();
    }
    t_explain(if up { "staircase up" } else { "staircase down" }, loc)
}

/// C `engrave.c read_engr_at`. Blind, the hero feels only what is engraved
/// or burned, and only on a floor in reach.
fn read_engr_at(w: &SimulationWorld, c: Coord) -> Vec<String> {
    let Some(e) = w.level.get_engraving(c).filter(|e| !e.text.is_empty()) else {
        return Vec::new();
    };
    let (kind, felt) = match e.medium {
        EngravingMedium::Dust(_) => ("dust", false),
        EngravingMedium::Carved(_) => ("engrave", true),
        EngravingMedium::Burned => ("burn", true),
        EngravingMedium::Marked(_) => ("mark", false),
    };
    let blind = hero_blind(w);
    if blind && !(felt && w.can_reach_floor()) {
        return Vec::new();
    }
    let ice = matches!(w.level.get_tile(c), Tile::Pool { frozen: true });
    let loc = w.locale;
    let words = match blind {
        true => Messages::you_feel_the_words(&e.text, loc),
        false => Messages::you_read(&e.text, loc),
    };
    vec![
        Messages::engraving_here(kind, w.surface(c), ice, loc),
        words,
    ]
}
