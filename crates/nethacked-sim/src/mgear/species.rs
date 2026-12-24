//! What a species can wear and hold with (C mondata.c's functions of a
//! `permonst *` that mondata.h's macros do not cover, polyself.c `mbodypart`).

use nethacked_data::mondata::{bigmonst, humanoid, is_whirly, noncorporeal, slithy};
use nethacked_data::monsters::{MonsterSize, MonsterSpeciesId as Pm};
use nethacked_data::ruleset::MonsterDef;
use nethacked_i18n::MonHand;
use nethacked_types::AttackType;

/// C `sliparm(ptr)`: the creature slips out of armor.
// C: mondata.c sliparm
pub(crate) fn sliparm(ptr: &MonsterDef) -> bool {
    is_whirly(ptr) || ptr.size <= MonsterSize::Small || noncorporeal(ptr)
}

/// C `breakarm(ptr)`: the creature breaks out of armor.
// C: mondata.c breakarm
pub(crate) fn breakarm(ptr: &MonsterDef) -> bool {
    if sliparm(ptr) {
        return false;
    }
    bigmonst(ptr)
        || (ptr.size > MonsterSize::Small && !humanoid(ptr))
        // special cases of humanoids that cannot wear suits
        || matches!(ptr.id, Some(Pm::MARILITH | Pm::WINGED_GARGOYLE))
}

/// C `cantweararm(ptr)`: no suit, cloak or shirt fits it.
// C: mondata.h cantweararm
pub(crate) fn cantweararm(ptr: &MonsterDef) -> bool {
    breakarm(ptr) || sliparm(ptr)
}

/// C `num_horns(ptr)`.
// C: mondata.c num_horns
pub(crate) fn num_horns(ptr: &MonsterDef) -> u32 {
    match ptr.id {
        Some(Pm::HORNED_DEVIL | Pm::MINOTAUR | Pm::ASMODEUS | Pm::BALROG) => 2,
        Some(Pm::WHITE_UNICORN | Pm::GRAY_UNICORN | Pm::BLACK_UNICORN | Pm::KI_RIN) => 1,
        _ => 0,
    }
}

/// C `has_horns(ptr)`.
// C: mondata.h has_horns
pub(crate) fn has_horns(ptr: &MonsterDef) -> bool {
    num_horns(ptr) > 0
}

/// C `WrappingAllowed(mptr)`: any size between small and huge fits a mummy
/// wrapping.
// C: obj.h WrappingAllowed
pub(crate) fn wrapping_allowed(ptr: &MonsterDef) -> bool {
    humanoid(ptr)
        && ptr.size >= MonsterSize::Small
        && ptr.size <= MonsterSize::Huge
        && !noncorporeal(ptr)
        && ptr.glyph != 'C' // S_CENTAUR
        && !matches!(ptr.id, Some(Pm::MARILITH | Pm::WINGED_GARGOYLE))
}

/// C `attacktype(ptr, atyp)`.
// C: mondata.c attacktype
pub(crate) fn attacktype(ptr: &MonsterDef, atyp: AttackType) -> bool {
    ptr.attacks.iter().any(|a| a.at == atyp)
}

/// C `mbodypart(mon, HAND)`: what a monster holds a thing in.
// C: polyself.c mbodypart (its HAND column)
pub(crate) fn mon_hand(ptr: &MonsterDef) -> MonHand {
    let is = |id: Pm| ptr.id == Some(id);
    let mlet = ptr.glyph;
    // S_DOG, S_FELINE, S_RODENT
    if matches!(mlet, 'd' | 'f' | 'r') || is(Pm::OWLBEAR) {
        return MonHand::Paw;
    }
    if mlet == 'Y' {
        return MonHand::Hand; // S_YETI has opposable thumbs
    }
    // C not_claws[]: S_HUMAN, S_MUMMY, S_ZOMBIE, S_ANGEL, S_NYMPH,
    // S_LEPRECHAUN, S_QUANTMECH, S_VAMPIRE, S_ORC, S_GIANT
    let not_claws = "@MZAnlQVoH".contains(mlet);
    if humanoid(ptr)
        && attacktype(ptr, AttackType::Claw)
        && !not_claws
        && !is(Pm::STONE_GOLEM)
        && !is(Pm::AMOROUS_DEMON)
    {
        return MonHand::Claw;
    }
    if is(Pm::JELLYFISH) || is(Pm::KRAKEN) {
        return MonHand::Tentacle;
    }
    if humanoid(ptr) {
        return MonHand::Hand;
    }
    match mlet {
        'c' => MonHand::Wing, // S_COCKATRICE
        _ if is(Pm::RAVEN) => MonHand::Wing,
        'C' | 'u' => MonHand::Forehoof, // S_CENTAUR, S_UNICORN
        _ if is(Pm::KI_RIN) || is(Pm::ROTHE) => MonHand::Forehoof,
        'y' => MonHand::Ray,         // S_LIGHT
        ';' => MonHand::PectoralFin, // S_EEL
        'w' => MonHand::Segment,     // S_WORM
        's' => MonHand::Pedipalp,    // S_SPIDER
        _ if slithy(ptr) => MonHand::ScaleGap,
        'e' => MonHand::Tentacle,          // S_EYE
        'j' | 'P' | 'b' => MonHand::Grasp, // S_JELLY, S_PUDDING, S_BLOB
        'v' | 'E' => MonHand::Swirl,       // S_VORTEX, S_ELEMENTAL
        'F' => MonHand::Strand,            // S_FUNGUS
        _ => MonHand::Foreclaw,
    }
}
