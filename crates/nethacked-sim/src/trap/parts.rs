//! The parts of a body that a trap hurts (C polyself.c `mbodypart`), card T1.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::{humanoid, slithy};
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::MonsterSpeciesId as M;

use crate::mgear::species::mon_hand;
use crate::world::SimulationWorld;
use nethacked_i18n::makeplural;

/// The columns of C's `enum body_part_types` that a line speaks of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Arm,
    Eye,
    Face,
    Finger,
    Foot,
    Hand,
    Head,
    Leg,
    Neck,
    Spine,
    Stomach,
    Fingertip,
    /// "light headed", "viscous".
    LightHeaded,
    Nose,
    Toe,
    Hair,
    Blood,
    Lung,
}

/// The columns of [`Part`] of one of `mbodypart`'s tables.
type Parts = [&'static str; 18];

const HUMANOID: Parts = [
    "arm",
    "eye",
    "face",
    "finger",
    "foot",
    "hand",
    "head",
    "leg",
    "neck",
    "spine",
    "stomach",
    "fingertip",
    "light headed",
    "nose",
    "toe",
    "hair",
    "blood",
    "lung",
];
const JELLY: Parts = [
    "pseudopod",
    "dark spot",
    "front",
    "pseudopod extension",
    "pseudopod root",
    "grasp",
    "cerebral area",
    "lower pseudopod",
    "middle",
    "surface",
    "stomach",
    "pseudopod extremity",
    "viscous",
    "sensor",
    "pseudopod extremity",
    "ripples",
    "juices",
    "surface",
];
const ANIMAL: Parts = [
    "forelimb",
    "eye",
    "face",
    "foreclaw",
    "rear claw",
    "foreclaw",
    "head",
    "rear limb",
    "neck",
    "spine",
    "stomach",
    "claw tip",
    "light headed",
    "nose",
    "rear claw tip",
    "fur",
    "blood",
    "lung",
];
const BIRD: Parts = [
    "wing",
    "eye",
    "face",
    "wing",
    "foot",
    "wing",
    "head",
    "leg",
    "neck",
    "spine",
    "stomach",
    "wing tip",
    "light headed",
    "bill",
    "toe",
    "feathers",
    "blood",
    "lung",
];
const HORSE: Parts = [
    "foreleg",
    "eye",
    "face",
    "forehoof",
    "rear hoof",
    "forehoof",
    "head",
    "rear leg",
    "neck",
    "backbone",
    "stomach",
    "hoof tip",
    "light headed",
    "nose",
    "rear hoof tip",
    "mane",
    "blood",
    "lung",
];
const SPHERE: Parts = [
    "appendage",
    "optic nerve",
    "body",
    "tentacle",
    "lower appendage",
    "tentacle",
    "body",
    "lower tentacle",
    "equator",
    "body",
    "interior",
    "tentacle tip",
    "rotational",
    "olfactory nerve",
    "lower tentacle tip",
    "cilia",
    "life force",
    "retina",
];
const FUNGUS: Parts = [
    "mycelium",
    "visual area",
    "front",
    "hypha",
    "root",
    "strand",
    "cap area",
    "rhizome",
    "stalk",
    "root",
    "interior",
    "hypha",
    "sporulated",
    "gill",
    "rhizome tip",
    "spores",
    "juices",
    "gill",
];
const VORTEX: Parts = [
    "region",
    "eye",
    "front",
    "minor current",
    "lower current",
    "swirl",
    "central core",
    "lower current",
    "center",
    "currents",
    "interior",
    "minor current",
    "addled",
    "leading edge",
    "edge",
    "currents",
    "life force",
    "center",
];
const SNAKE: Parts = [
    "vestigial limb",
    "eye",
    "face",
    "large scale",
    "rear region",
    "scale gap",
    "head",
    "rear region",
    "neck",
    "length",
    "stomach",
    "large scale tip",
    "light headed",
    "forked tongue",
    "rear scale",
    "scales",
    "blood",
    "lung",
];
const WORM: Parts = [
    "anterior segment",
    "light sensitive cell",
    "clitellum",
    "setae",
    "posterior segment",
    "segment",
    "anterior segment",
    "posterior",
    "clitellum",
    "length",
    "stomach",
    "setae",
    "over stretched",
    "prostomium",
    "posterior setae",
    "setae",
    "blood",
    "skin",
];
const SPIDER: Parts = [
    "pedipalp",
    "eye",
    "face",
    "pedipalp",
    "claw",
    "pedipalp",
    "cephalothorax",
    "leg",
    "cephalothorax",
    "abdomen",
    "digestive tract",
    "tarsus",
    "spun out",
    "labrum",
    "claw",
    "hair",
    "hemolymph",
    "book lung",
];
const FISH: Parts = [
    "fin",
    "eye",
    "premaxillary",
    "pelvic axillary",
    "anal fin",
    "pectoral fin",
    "head",
    "peduncle",
    "gills",
    "dorsal fin",
    "stomach",
    "pelvic fin",
    "played out",
    "nostril",
    "caudal fin",
    "scales",
    "blood",
    "gill",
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

/// C `mbodypart(mon, part)` of the species `ptr`.
// C: polyself.c mbodypart
pub(crate) fn mbodypart(ptr: &MonsterDef, part: Part) -> &'static str {
    let is = |id: M| ptr.id == Some(id);
    if part == Part::Hand {
        return mon_hand(ptr).en();
    }
    // S_DOG, S_FELINE, S_RODENT
    if matches!(ptr.glyph, 'd' | 'f' | 'r') || is(M::OWLBEAR) {
        match part {
            Part::Foot => return "rear paw",
            Part::Arm | Part::Leg => return HORSE[part as usize], // "foreleg", "rear leg"
            _ => {}
        }
    }
    if part == Part::Hair {
        match ptr.glyph {
            _ if is(M::SHARK) => return "skin", // sharks don't have scales
            'c' | 'D' => return SNAKE[part as usize], // S_COCKATRICE, S_DRAGON
            _ if is(M::ROTHE) => return ANIMAL[part as usize],
            _ => {}
        }
    }
    if part == Part::Nose && (is(M::MUMAK) || is(M::MASTODON)) {
        return "trunk";
    }
    let limb = matches!(part, Part::Arm | Part::Foot | Part::Finger | Part::Toe);
    if limb && (is(M::JELLYFISH) || is(M::KRAKEN)) {
        return "tentacle";
    }
    let upper = matches!(part, Part::Arm | Part::Finger | Part::Fingertip);
    if upper && ptr.glyph != 'Y' && humanoid(ptr) {
        return HUMANOID[part as usize];
    }
    match (ptr.glyph, part) {
        ('y', Part::Arm | Part::Finger | Part::Fingertip) => "ray", // S_LIGHT
        ('y', _) => "beam",
        (_, Part::Nose) if is(M::MUMAK) || is(M::MASTODON) => "trunk",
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

    /// C `body_part(EYE)`, `makeplural` unless `eyecount` is one, and whether it is.
    // C: polyself.c body_part
    pub(crate) fn eyes_word(&self) -> (String, bool) {
        let eye = self.body_part(self.player_id, Part::Eye);
        match self
            .youmonst_data()
            .is_some_and(|d| nethacked_data::mondata::eyecount(d) == 1)
        {
            true => (eye.into(), true),
            false => (makeplural(eye), false),
        }
    }

    /// C `body_part(HAND)`, `makeplural` for a two-handed `obj`, and whether it is.
    // C: polyself.c body_part
    pub(crate) fn hand_on(&self, obj: ItemId) -> (String, bool) {
        let hand = self.body_part(self.player_id, Part::Hand);
        match self.bimanual(Some(obj)) {
            true => (makeplural(hand), true),
            false => (hand.into(), false),
        }
    }

    /// C `!strcmp(body_part(HANDED), "handed")`: she has hands to be right- or left-handed with.
    // C: insight.c background_enlightenment
    pub fn is_handed(&self) -> bool {
        // typed: C's own test, of the column beside `HANDED`
        self.body_part(self.player_id, Part::Hand) == HUMANOID[Part::Hand as usize]
    }
}
