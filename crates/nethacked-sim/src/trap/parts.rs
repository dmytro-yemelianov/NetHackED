//! The parts of a body that a trap hurts (C polyself.c `mbodypart`), card T1.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{humanoid, slithy};
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::MonsterSpeciesId as M;

use crate::world::SimulationWorld;

/// The columns of C's `enum body_part_types` that a line speaks of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Arm,
    Foot,
    Head,
    Spine,
    Face,
    Finger,
    Eye,
}

/// `ARM`, `FOOT`, `HEAD`, `SPINE`, `FACE`, `FINGER` and `EYE` of one of
/// `mbodypart`'s tables.
type Parts = [&'static str; 7];

const HUMANOID: Parts = ["arm", "foot", "head", "spine", "face", "finger", "eye"];
const JELLY: Parts = [
    "pseudopod",
    "pseudopod root",
    "cerebral area",
    "surface",
    "front",
    "pseudopod extension",
    "dark spot",
];
const ANIMAL: Parts = [
    "forelimb",
    "rear claw",
    "head",
    "spine",
    "face",
    "foreclaw",
    "eye",
];
const BIRD: Parts = ["wing", "foot", "head", "spine", "face", "wing", "eye"];
const HORSE: Parts = [
    "foreleg",
    "rear hoof",
    "head",
    "backbone",
    "face",
    "forehoof",
    "eye",
];
const SPHERE: Parts = [
    "appendage",
    "lower appendage",
    "body",
    "body",
    "body",
    "tentacle",
    "optic nerve",
];
const FUNGUS: Parts = [
    "mycelium",
    "root",
    "cap area",
    "root",
    "front",
    "hypha",
    "visual area",
];
const VORTEX: Parts = [
    "region",
    "lower current",
    "central core",
    "currents",
    "front",
    "minor current",
    "eye",
];
const SNAKE: Parts = [
    "vestigial limb",
    "rear region",
    "head",
    "length",
    "face",
    "large scale",
    "eye",
];
const WORM: Parts = [
    "anterior segment",
    "posterior segment",
    "anterior segment",
    "length",
    "clitellum",
    "setae",
    "light sensitive cell",
];
const SPIDER: Parts = [
    "pedipalp",
    "claw",
    "cephalothorax",
    "abdomen",
    "face",
    "pedipalp",
    "eye",
];
const FISH: Parts = [
    "fin",
    "anal fin",
    "head",
    "dorsal fin",
    "premaxillary",
    "pelvic axillary",
    "eye",
];

/// The table of `ptr`'s kind of body.
// C: polyself.c mbodypart
fn parts_of(ptr: &MonsterDef) -> &'static Parts {
    let is = |id: M| ptr.id == Some(id);
    match ptr.glyph {
        'Y' if !is(M::OWLBEAR) => &HUMANOID, // S_YETI has opposable thumbs
        'c' => &BIRD,                        // S_COCKATRICE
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

/// C `mbodypart(mon, part)` of the species `ptr`; `mon_hand` is its HAND.
// C: polyself.c mbodypart
pub(crate) fn mbodypart(ptr: &MonsterDef, part: Part) -> &'static str {
    let is = |id: M| ptr.id == Some(id);
    // S_DOG, S_FELINE, S_RODENT
    if matches!(ptr.glyph, 'd' | 'f' | 'r') || is(M::OWLBEAR) {
        match part {
            Part::Foot => return "rear paw",
            Part::Arm => return HORSE[Part::Arm as usize],
            _ => {}
        }
    }
    let limb = matches!(part, Part::Arm | Part::Foot | Part::Finger);
    if limb && (is(M::JELLYFISH) || is(M::KRAKEN)) {
        return "tentacle";
    }
    let upper = matches!(part, Part::Arm | Part::Finger);
    if upper && ptr.glyph != 'Y' && humanoid(ptr) {
        return HUMANOID[part as usize];
    }
    match (ptr.glyph, part) {
        ('y', Part::Arm | Part::Finger) => "ray", // S_LIGHT
        ('y', _) => "beam",
        (_, Part::Head) if is(M::STALKER) => "head",
        (_, Part::Eye) if is(M::FLOATING_EYE) => "cornea",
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
