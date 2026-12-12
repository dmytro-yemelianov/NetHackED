//! C `#define`s that more than one crate reads: one home each, with its C line.
//! A value the extractor has (a table) is read from the generated files instead.

/// C `COLNO` (global.h:382): the map's width.
pub const COLNO: usize = 80;
/// C `ROWNO` (global.h:383): the map's height.
pub const ROWNO: usize = 21;
/// C `BUFSZ` (global.h:389): the size of a text buffer, `getlin`'s too.
pub const BUFSZ: usize = 256;
/// C `LARGEST_INT` (global.h:135): the largest `int` C counts with.
pub const LARGEST_INT: u32 = 32767;
/// C `MAXULEV` (global.h:413): the highest experience level.
pub const MAXULEV: u32 = 30;
/// C `BOLT_LIM` (hack.h:49): the distance from which ranged attacks are made.
pub const BOLT_LIM: i32 = 8;
/// C `CORPSTAT_GENDER` (hack.h:1190): the bits of `spe` that hold the gender of a corpse.
pub const CORPSTAT_GENDER: i8 = 0x03;
/// C `CORPSTAT_HISTORIC` (hack.h:1191): a statue is historic (a bit of its `spe`).
pub const CORPSTAT_HISTORIC: i8 = 0x04;
/// C `CORPSTAT_RANDOM` (hack.h:1197): no gender was set.
pub const CORPSTAT_RANDOM: i8 = 0;
/// C `CORPSTAT_FEMALE` (hack.h:1198).
pub const CORPSTAT_FEMALE: i8 = 1;
/// C `CORPSTAT_MALE` (hack.h:1199).
pub const CORPSTAT_MALE: i8 = 2;
/// C `CORPSTAT_NEUTER` (hack.h:1200).
pub const CORPSTAT_NEUTER: i8 = 3;
/// C `ROTTEN_TIN` (hack.h:1397): an index of `tintxts[]`.
pub const ROTTEN_TIN: i8 = 0;
/// C `HOMEMADE_TIN` (hack.h:1398): an index of `tintxts[]`.
pub const HOMEMADE_TIN: i8 = 1;
