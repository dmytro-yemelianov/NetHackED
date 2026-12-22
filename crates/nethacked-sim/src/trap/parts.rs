//! The parts of a body that a trap hurts (C polyself.c `mbodypart`), card T1.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{humanoid, slithy};
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::MonsterSpeciesId as M;

use crate::mgear::species::mon_hand;
use crate::world::SimulationWorld;

/// The columns of C's `enum body_part_types` that a trap speaks of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Arm,
    Finger,
    Foot,
    Hand,
    Head,
    Spine,
}

/// The columns of [`Part`] of one of `mbodypart`'s tables.
type Parts = [&'static str; 6];

const HUMANOID: Parts = ["arm", "finger", "foot", "hand", "head", "spine"];
const JELLY: Parts = [
    "pseudopod",
    "pseudopod extension",
    "pseudopod root",
    "grasp",
    "cerebral area",
    "surface",
];
const ANIMAL: Parts = [
    "forelimb",
    "foreclaw",
    "rear claw",
    "foreclaw",
    "head",
    "spine",
];
const BIRD: Parts = ["wing", "wing", "foot", "wing", "head", "spine"];
const HORSE: Parts = [
    "foreleg",
    "forehoof",
    "rear hoof",
    "forehoof",
    "head",
    "backbone",
];
const SPHERE: Parts = [
    "appendage",
    "tentacle",
    "lower appendage",
    "tentacle",
    "body",
    "body",
];
const FUNGUS: Parts = ["mycelium", "hypha", "root", "strand", "cap area", "root"];
const VORTEX: Parts = [
    "region",
    "minor current",
    "lower current",
    "swirl",
    "central core",
    "currents",
];
const SNAKE: Parts = [
    "vestigial limb",
    "large scale",
    "rear region",
    "scale gap",
    "head",
    "length",
];
const WORM: Parts = [
    "anterior segment",
    "setae",
    "posterior segment",
    "segment",
    "anterior segment",
    "length",
];
const SPIDER: Parts = [
    "pedipalp",
    "pedipalp",
    "claw",
    "pedipalp",
    "cephalothorax",
    "abdomen",
];
const FISH: Parts = [
    "fin",
    "pelvic axillary",
    "anal fin",
    "pectoral fin",
    "head",
    "dorsal fin",
];

/// The table of `ptr`'s kind of body.
// C: polyself.c mbodypart
fn parts_of(ptr: &MonsterDef) -> &'static Parts {
    let is = |id: M| ptr.id == Some(id);
    match ptr.glyph {
        'c' => &BIRD, // S_COCKATRICE
        _ if is(M::RAVEN) => &BIRD,
        'C' | 'u' => &HORSE, // S_CENTAUR, S_UNICORN
        _ if is(M::KI_RIN) || is(M::ROTHE) => &HORSE,
        ';' if !is(M::JELLYFISH) => &FISH, // S_EEL
        'w' => &WORM,                      // S_WORM
        's' => &SPIDER,                    // S_SPIDER
        _ if slithy(ptr) => &SNAKE,
        'e' => &SPHERE,                  // S_EYE
        'j' | 'P' | 'b' | ';' => &JELLY, // S_JELLY, S_PUDDING, S_BLOB
        'v' | 'E' => &VORTEX,            // S_VORTEX, S_ELEMENTAL
        'F' => &FUNGUS,                  // S_FUNGUS
        _ if humanoid(ptr) => &HUMANOID,
        _ => &ANIMAL,
    }
}

/// C `mbodypart(mon, part)` of the species `ptr`.
// C: polyself.c mbodypart
pub(crate) fn mbodypart(ptr: &MonsterDef, part: Part) -> &'static str {
    let is = |id: M| ptr.id == Some(id);
    if part == Part::Hand {
        return mon_hand(ptr).en();
    }
    let of_human = HUMANOID[part as usize];
    // S_DOG, S_FELINE, S_RODENT
    if matches!(ptr.glyph, 'd' | 'f' | 'r') || is(M::OWLBEAR) {
        match part {
            Part::Foot => return "rear paw",
            Part::Arm => return HORSE[part as usize],
            _ => {}
        }
    } else if ptr.glyph == 'Y' {
        return of_human; // S_YETI has opposable thumbs
    }
    let limb = matches!(part, Part::Arm | Part::Finger | Part::Foot);
    if limb && (is(M::JELLYFISH) || is(M::KRAKEN)) {
        return "tentacle";
    }
    let upper = limb && part != Part::Foot;
    if upper && humanoid(ptr) {
        return of_human;
    }
    match (ptr.glyph, part) {
        ('y', _) if upper => "ray", // S_LIGHT
        ('y', _) => "beam",
        (_, Part::Head) if is(M::STALKER) => "head",
        _ => parts_of(ptr)[part as usize],
    }
}

impl SimulationWorld {
    /// C `mbodypart(who, part)`, and `body_part(part)` of the hero.
    // C: polyself.c mbodypart, body_part
    pub(crate) fn body_part(&self, who: ActorId, part: Part) -> &'static str {
        let ptr = match who == self.player_id {
            true => self.youmonst_data(),
            false => self.mdat(who),
        };
        ptr.map_or(HUMANOID[part as usize], |ptr| mbodypart(ptr, part))
    }
}
