//! The alignment of a level file's monster or altar.

use nethacked_lua::Error;
use nethacked_lua::Value;

use super::State;
use crate::peace::alignment_type;
use crate::splev::lua::args::get_table_option;
use crate::world::SimulationWorld;

/// C `AM_NONE`, `AM_CHAOTIC`, `AM_NEUTRAL`, `AM_LAWFUL`, `AM_MASK` (align.h).
const AM_NONE: u32 = 0x00;
const AM_CHAOTIC: u32 = 0x01;
const AM_NEUTRAL: u32 = 0x02;
const AM_LAWFUL: u32 = 0x04;
const AM_MASK: u32 = 0x07;
/// C `AM_SPLEV_CO` (align.h): the hero's alignment.
const AM_SPLEV_CO: u32 = 0x20;
/// C `AM_SPLEV_NONCO` (align.h): not the hero's alignment.
const AM_SPLEV_NONCO: u32 = 0x40;
/// C `AM_SPLEV_RANDOM` (align.h).
pub const AM_SPLEV_RANDOM: u32 = 0x80;

/// C `A_NONE` (align.h).
const A_NONE: i8 = -128;

/// C `Amask2align(x)`.
// C: align.h Amask2align
pub(super) fn amask2align(x: u32) -> i8 {
    match x & AM_MASK {
        AM_NONE => A_NONE,
        AM_LAWFUL => 1,
        mask => mask as i8 - 2,
    }
}

/// C `Align2amask(x)` of a hero's alignment, which is never `A_NONE`.
// C: align.h Align2amask
fn align2amask(x: i32) -> u32 {
    match x {
        1 => AM_LAWFUL,
        x => (x + 2) as u32,
    }
}

/// The field `align`.
// C: sp_lev.c get_table_align
pub fn get_table_align(lua: &mut State, args: &[Value]) -> Result<u32, Error> {
    let gtaligns = [
        ("noalign", AM_NONE),
        ("law", AM_LAWFUL),
        ("neutral", AM_NEUTRAL),
        ("chaos", AM_CHAOTIC),
        ("coaligned", AM_SPLEV_CO),
        ("noncoaligned", AM_SPLEV_NONCO),
        ("random", AM_SPLEV_RANDOM),
    ];
    let names = gtaligns.map(|(name, _)| name);
    let a = get_table_option(lua, args, "align", Some("random"), &names)?;
    Ok(gtaligns[a].1)
}

impl SimulationWorld {
    /// C `u.ualignbase[A_ORIGINAL]`: the engine keeps the alignment under a helm of opposite
    /// alignment, and no older one.
    fn ualignbase_original(&self) -> i32 {
        // not modelled: the alignment before a conversion (M7)
        let base = self.worn.takeoff.ualignbase;
        alignment_type(base.unwrap_or(self.hero_alignment()))
    }

    // C: sp_lev.c noncoalignment
    fn noncoalignment(&mut self, alignment: i32) -> i32 {
        let k = self.rn2(2) != 0;
        match (alignment, k) {
            (0, true) => -1,
            (0, false) => 1,
            (alignment, true) => -alignment,
            (_, false) => 0,
        }
    }

    /// The alignment mask of a level file without C's extra values. By chance it is the
    /// hero's or the level's in 80 of 100 cases.
    // C: sp_lev.c sp_amask_to_amask
    pub fn sp_amask_to_amask(&mut self, sp_amask: u32) -> u32 {
        match sp_amask {
            AM_SPLEV_CO => align2amask(self.ualignbase_original()),
            AM_SPLEV_NONCO => {
                // C's macro Align2amask draws anew each time it reads its argument, so that
                // what is no lawful one at first can still be the mask 3
                let original = self.ualignbase_original();
                self.noncoalignment(original); // == A_NONE is never so
                match self.noncoalignment(original) {
                    1 => AM_LAWFUL,
                    _ => (self.noncoalignment(original) + 2) as u32,
                }
            }
            AM_SPLEV_RANDOM => self.induced_align(80),
            _ => sp_amask & AM_MASK,
        }
    }
}
