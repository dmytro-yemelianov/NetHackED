//! C `sp_lev.c` `trap_types[]`: the names the level files give the traps.

use nethacked_types::TrapType;

/// In C's order, without its last row `random` (-1).
// C: sp_lev.c trap_types
pub const TRAP_TYPES: [(&str, TrapType); 23] = [
    ("arrow", TrapType::Arrow),
    ("dart", TrapType::Dart),
    ("falling rock", TrapType::RockFall),
    ("board", TrapType::SqueakyBoard),
    ("bear", TrapType::BearTrap),
    ("land mine", TrapType::Landmine),
    ("rolling boulder", TrapType::RollingBoulder),
    ("sleep gas", TrapType::SleepingGas),
    ("rust", TrapType::Rust),
    ("fire", TrapType::Fire),
    ("pit", TrapType::Pit),
    ("spiked pit", TrapType::SpikedPit),
    ("hole", TrapType::Hole),
    ("trap door", TrapType::TrapDoor),
    ("teleport", TrapType::Teleport),
    ("level teleport", TrapType::LevelTeleport),
    ("magic portal", TrapType::MagicPortal),
    ("web", TrapType::Web),
    ("statue", TrapType::Statue),
    ("magic", TrapType::Magic),
    ("anti magic", TrapType::AntiMagic),
    ("polymorph", TrapType::Polymorph),
    ("vibrating square", TrapType::VibratingSquare),
];

// C: sp_lev.c get_trapname_bytype
pub fn get_trapname_bytype(ttyp: TrapType) -> Option<&'static str> {
    let row = TRAP_TYPES.iter().find(|(_, t)| *t == ttyp);
    row.map(|&(name, _)| name)
}
