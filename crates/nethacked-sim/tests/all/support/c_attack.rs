//! A C attack of a trace's `call` line (monattk.h `AT_*`, `AD_*`) as the
//! engine's [`Attack`].

use nethacked_sim::oracle::CallArgs;
use nethacked_types::{Attack, AttackType, DamageType};

/// C `AT_*` (monattk.h) as the engine's type.
pub fn c_at(n: i64) -> AttackType {
    use AttackType as A;
    match n {
        0 => A::Passive,
        1 => A::Claw,
        2 => A::Bite,
        3 => A::Kick,
        4 => A::Butt,
        5 => A::Touch,
        6 => A::Sting,
        7 => A::Hug,
        10 => A::Spit,
        11 => A::Engulf,
        12 => A::Breath,
        13 => A::Explode,
        14 => A::Boom,
        15 => A::Gaze,
        16 => A::Tentacle,
        254 => A::Weapon,
        255 => A::Magic,
        other => panic!("not an AT_ number: {other}"),
    }
}

/// C `AD_*` (monattk.h) as the engine's type.
pub fn c_ad(n: i64) -> DamageType {
    use DamageType as D;
    const ADS: [D; 44] = [
        D::Phys,
        D::MagicMissile,
        D::Fire,
        D::Cold,
        D::Sleep,
        D::Disintegrate,
        D::Elec,
        D::DrainStr,
        D::Acid,
        D::Phys,
        D::Phys,
        D::Blind,
        D::Stun,
        D::Slow,
        D::Paralyze,
        D::DrainLife,
        D::DrainEnergy,
        D::Legs,
        D::Stone,
        D::Sticky,
        D::StealGold,
        D::StealItem,
        D::Seduce,
        D::Teleport,
        D::Rust,
        D::Confuse,
        D::Digest,
        D::Heal,
        D::Wrap,
        D::Lycanthropy,
        D::DrainDex,
        D::DrainCon,
        D::DrainInt,
        D::Disease,
        D::Decay,
        D::SeduceSex,
        D::Hallucinate,
        D::Death,
        D::Pestilence,
        D::Famine,
        D::Slime,
        D::Disenchant,
        D::Corrode,
        D::Polymorph,
    ];
    match n {
        240 => D::Clerical,
        241 => D::Spell,
        242 => D::RandomBreath,
        252 => D::StealAmulet,
        253 => D::Curse,
        n => ADS[n as usize],
    }
}

/// The attack of a `call` line: its `aatyp`, `adtyp`, `damn` and `damd`.
pub fn call_attack(a: &CallArgs) -> Attack {
    Attack {
        at: c_at(a.int("aatyp")),
        ad: c_ad(a.int("adtyp")),
        n: a.int("damn") as u8,
        d: a.int("damd") as u8,
    }
}
