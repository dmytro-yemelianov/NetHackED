//! What the callers of `mintrap` say (hack.h). The function is `trap/dotrap.rs`.

/// C hack.h `mintrapflags`: what the caller of `mintrap` says of how the
/// monster came to the trap.
pub mod mintrapflags {
    /// C `NO_TRAP_FLAGS`.
    pub const NO_TRAP_FLAGS: u32 = 0x00;
    /// C `FORCETRAP`: triggering not left to chance.
    pub const FORCETRAP: u32 = 0x01;
    /// C `NOWEBMSG`: suppress the stumble into a web message.
    pub const NOWEBMSG: u32 = 0x02;
    /// C `FORCEBUNGLE`: adjustments appropriate for bungling.
    pub const FORCEBUNGLE: u32 = 0x04;
    /// C `RECURSIVETRAP`: the trap changed into another type this same turn.
    pub const RECURSIVETRAP: u32 = 0x08;
    /// C `TOOKPLUNGE`: used `>` to enter a pit below.
    pub const TOOKPLUNGE: u32 = 0x10;
    /// C `VIASITTING`: `#sit` while on the trap.
    pub const VIASITTING: u32 = 0x20;
    /// C `FAILEDUNTRAP`: the trap goes off as `#untrap` fails.
    pub const FAILEDUNTRAP: u32 = 0x40;
    /// C `HURTLING`: the monster hurtles through the air.
    pub const HURTLING: u32 = 0x80;
}
