//! The commands that make sense now, for a panel of buttons: what lies under
//! the hero, who and what is beside her, and what she carries.
//!
//! They come from the scene, so from what the hero knows: a button never
//! tells of a hidden door or an unseen trap. An item command is there when
//! its own `getobj` callback suggests something ([`crate::filters`]). A
//! command that is left out can still be given; nothing is refused by this.

use nethacked_scene::{Creature, Feature, Pos, Scene, Sense, Terrain, Trap};
use nethacked_sim::{Coord, SimulationWorld};
use nethacked_types::ItemClass;

use crate::filters;
use crate::getobj::{carried, carried_ids, Fit, ItemQuery};
use crate::scene::SceneTracker;
use crate::session::AgentSession;

/// How far a missile is offered for: C `BOLT_LIM`.
const REACH: i32 = 8;

impl AgentSession {
    /// The names (as [`crate::keymap::command_for_name`] takes them) of the
    /// commands that fit now: those of her square first, then of the squares
    /// beside it, then of the pack.
    pub fn actions(&self) -> Vec<&'static str> {
        // A tracker of its own: the page's scenes keep their numbers.
        let scene = SceneTracker::new().translate(self.world(), &[], &[]);
        let mut out = Vec::new();
        offer_here(self.world(), &scene, &mut out);
        offer_beside(self.world(), &scene, &mut out);
        offer_pack(self.world(), &scene, &mut out);
        out
    }
}

/// Whether the command's prompt would list something.
pub(crate) fn suggests(w: &SimulationWorld, q: &ItemQuery) -> bool {
    (0..carried_ids(w).len()).any(|i| (q.fit)(w, i) == Fit::Suggest)
}

/// Whether a corpse lies at her feet.
pub(crate) fn corpse_here(w: &SimulationWorld) -> bool {
    let pile = w.arena.items_at_floor(w.hero_coord());
    pile.iter().any(|id| w.arena.items[*id].is_corpse())
}

fn offer_here(w: &SimulationWorld, scene: &Scene, out: &mut Vec<&'static str>) {
    let Some(cell) = scene.cell(scene.hero.at) else {
        return;
    };
    match cell.feature {
        Some(Feature::Stairs { up, .. } | Feature::Ladder { up, .. }) => {
            out.push(if up { "up" } else { "down" });
        }
        Some(Feature::Altar { .. }) if suggests(w, &filters::OFFER) || corpse_here(w) => {
            out.push("offer");
        }
        _ => {}
    }
    if cell.objects.is_some() {
        out.push("pickup");
    }
}

fn offer_beside(w: &SimulationWorld, scene: &Scene, out: &mut Vec<&'static str>) {
    let at = scene.hero.at;
    let next = |p: Pos| p != at && p.x.abs_diff(at.x) <= 1 && p.y.abs_diff(at.y) <= 1;
    let (mut open, mut close, mut untrap) = (false, false, false);
    for (dx, dy) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))) {
        let (x, y) = (i32::from(at.x) + dx, i32::from(at.y) + dy);
        let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else {
            continue;
        };
        let Some(cell) = scene.cell(Pos { x, y }) else {
            continue;
        };
        match cell.terrain {
            // Someone in the doorway keeps the door open.
            Some(Terrain::Door { open: true, .. }) => {
                close |= (dx, dy) != (0, 0) && scene.creature_at(Pos { x, y }).is_none();
            }
            Some(Terrain::Door { open: false, .. }) => open = true,
            _ => {}
        }
        untrap |= cell.trap.is_some_and(can_untrap);
    }
    if open {
        out.extend(["open", "kick"]);
    }
    if close {
        out.push("close");
    }
    if untrap {
        out.push("untrap");
    }
    if w.container_here() {
        out.extend(["loot", "tip"]);
    }
    let seen = scene.creatures.iter().filter(|c| c.sense == Sense::Seen);
    if seen.clone().any(|c| next(c.at) && !c.pet && peaceful(w, c)) {
        out.push("chat");
    }
    let foe = |c: &Creature| !c.pet && !c.ridden && in_line(at, c.at) && !peaceful(w, c);
    if seen.clone().any(foe) {
        if w.uquiver().is_some() {
            out.push("fire");
        } else if suggests(w, &filters::THROW) {
            out.push("throw");
        }
    }
}

/// The traps a hero may disarm.
fn can_untrap(t: Trap) -> bool {
    use Trap::*;
    matches!(
        t,
        ArrowTrap | DartTrap | SqueakyBoard | BearTrap | LandMine | Web
    )
}

/// On one of the eight lines from `a`, near enough to shoot at.
fn in_line(a: Pos, b: Pos) -> bool {
    let (dx, dy) = (a.x.abs_diff(b.x), a.y.abs_diff(b.y));
    (dx == 0 || dy == 0 || dx == dy) && i32::from(dx.max(dy)) <= REACH
}

/// A creature in sight that is at peace: a look at it (`;`) says so.
fn peaceful(w: &SimulationWorld, c: &Creature) -> bool {
    let at = Coord::new(c.at.x.into(), c.at.y.into());
    let mut there = w
        .arena
        .actors
        .iter()
        .filter(|(_, m)| Some(m.coord) == at && !m.is_dead);
    there.any(|(_, m)| m.is_peaceful)
}

fn offer_pack(w: &SimulationWorld, scene: &Scene, out: &mut Vec<&'static str>) {
    let ids = carried_ids(w);
    if ids.iter().any(|&id| w.is_unpaid(id)) {
        out.extend(["pay", "inventorybill"]);
    }
    let class = |c: ItemClass| (0..ids.len()).any(|i| carried(w, i).is_some_and(|o| o.class == c));
    if class(ItemClass::Wand) {
        out.push("zap");
    }
    if !w.spells.spl_book.is_empty() {
        out.push("cast");
    }
    // The blind read nothing but what they know by heart.
    let sighted = !scene.hero.blind;
    let asks: [(&'static str, &ItemQuery<'static>, bool); 6] = [
        ("eat", filters::eat_query(w), true),
        ("quaff", &filters::DRINK, true),
        ("read", &filters::READ, sighted),
        ("wear", &filters::WEAR, true),
        ("puton", &filters::PUT_ON, true),
        ("apply", &filters::APPLY, true),
    ];
    let fits = asks.iter().filter(|(_, q, may)| *may && suggests(w, q));
    out.extend(fits.map(|(name, ..)| *name));
}
