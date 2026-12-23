//! C `wall_angle` (display.c): the symbol of a wall by its type, its mode
//! and the sides it has been seen from.

use nethacked_data::symbols::cmap::*;
use nethacked_types::WallType;

use super::mode::*;
use super::{SV0, SV1, SV2, SV3, SV4, SV5, SV6, SV7};

/// C `only(sv, bits)`: some of `bits` and nothing else.
// C: display.c wall_angle
fn only(sv: u8, bits: u8) -> bool {
    sv & bits != 0 && sv & !bits == 0
}

/// C `wall_angle(lev)`: the map symbol of a wall `typ` of the mode `wmode`
/// (`wall_info & WM_MASK`) seen from the sides `seenv`, which are not none. A
/// mode the type has not is C's `impossible`, which shows rock.
// C: display.c wall_angle
pub fn wall_angle(typ: WallType, wmode: u8, seenv: u8) -> usize {
    match typ {
        // all T walls are rotated to a tdwall
        WallType::TuWall => twall(wmode, seenv.rotate_right(4)).sym(TU),
        WallType::TlWall => twall(wmode, seenv.rotate_right(2)).sym(TL),
        WallType::TrWall => twall(wmode, seenv.rotate_right(6)).sym(TR),
        WallType::TdWall => twall(wmode, seenv).sym(TD),
        WallType::Vertical => {
            let left = SV1 | SV2 | SV3 | SV4 | SV5;
            let right = SV0 | SV1 | SV5 | SV6 | SV7;
            straight(S_vwall, wmode, seenv, left, right)
        }
        WallType::Horizontal => {
            let top = SV3 | SV4 | SV5 | SV6 | SV7;
            let bottom = SV0 | SV1 | SV2 | SV3 | SV7;
            straight(S_hwall, wmode, seenv, top, bottom)
        }
        WallType::TlCorner => corner(S_tlcorn, wmode, seenv, SV3 | SV4 | SV5, SV4),
        WallType::TrCorner => corner(S_trcorn, wmode, seenv, SV5 | SV6 | SV7, SV6),
        WallType::BlCorner => corner(S_blcorn, wmode, seenv, SV1 | SV2 | SV3, SV2),
        WallType::BrCorner => corner(S_brcorn, wmode, seenv, SV7 | SV0 | SV1, SV0),
        WallType::CrossWall => crosswall(wmode, seenv),
    }
}

/// What a tdwall looks like: C's columns of `wall_matrix`.
#[derive(Clone, Copy)]
enum T {
    Stone,
    TlCorn,
    TrCorn,
    HWall,
    TdWall,
}

/// C's rows of `wall_matrix`: the symbols of `T` after `Stone` for a wall
/// that was rotated to a tdwall.
// C: display.c wall_matrix
const TD: [usize; 4] = [S_tlcorn, S_trcorn, S_hwall, S_tdwall];
const TL: [usize; 4] = [S_trcorn, S_brcorn, S_vwall, S_tlwall];
const TU: [usize; 4] = [S_brcorn, S_blcorn, S_hwall, S_tuwall];
const TR: [usize; 4] = [S_blcorn, S_tlcorn, S_vwall, S_trwall];

impl T {
    fn sym(self, [tlcorn, trcorn, hwall, tdwall]: [usize; 4]) -> usize {
        match self {
            T::Stone => S_stone,
            T::TlCorn => tlcorn,
            T::TrCorn => trcorn,
            T::HWall => hwall,
            T::TdWall => tdwall,
        }
    }
}

/// `do_twall`: a tdwall of the mode `wmode`. Where C calls `t_warn`, it shows
/// rock.
// C: display.c wall_angle
fn twall(wmode: u8, seenv: u8) -> T {
    let any = |bits: u8| seenv & bits != 0;
    match wmode {
        0 => match () {
            _ if seenv == SV4 => T::TlCorn,
            _ if seenv == SV6 => T::TrCorn,
            _ if any(SV3 | SV5 | SV7) || (any(SV4) && any(SV6)) => T::TdWall,
            _ if any(SV0 | SV1 | SV2) && any(SV4 | SV6) => T::TdWall,
            _ if any(SV0 | SV1 | SV2) => T::HWall,
            _ => T::Stone,
        },
        WM_T_LONG => match () {
            _ if any(SV3 | SV4) && !any(SV5 | SV6 | SV7) => T::TlCorn,
            _ if any(SV6 | SV7) && !any(SV3 | SV4 | SV5) => T::TrCorn,
            _ if any(SV5) || (any(SV3 | SV4) && any(SV6 | SV7)) => T::TdWall,
            _ => T::Stone, // only SV0|SV1|SV2
        },
        WM_T_BL => match () {
            _ if only(seenv, SV4 | SV5) => T::TlCorn,
            _ if any(SV0 | SV1 | SV2 | SV7) && !any(SV3 | SV4 | SV5) => T::HWall,
            _ if only(seenv, SV6) => T::Stone,
            _ => T::TdWall,
        },
        WM_T_BR => match () {
            _ if only(seenv, SV5 | SV6) => T::TrCorn,
            _ if any(SV0 | SV1 | SV2 | SV3) && !any(SV5 | SV6 | SV7) => T::HWall,
            _ if only(seenv, SV4) => T::Stone,
            _ => T::TdWall,
        },
        _ => T::Stone,
    }
}

/// A vertical or horizontal wall `sym`: with an unfinished side it shows from
/// the sides `one` (mode 1) or `two` (mode 2).
// C: display.c wall_angle
fn straight(sym: usize, wmode: u8, seenv: u8, one: u8, two: u8) -> usize {
    let shown = match wmode {
        0 => seenv != 0,
        WM_W_LEFT => seenv & one != 0,
        WM_W_RIGHT => seenv & two != 0,
        _ => false,
    };
    if shown {
        sym
    } else {
        S_stone
    }
}

/// C `set_corner`: a corner `which`; rock outside of it shows it from the
/// sides `outer`, rock inside from any but `inner`.
// C: display.c wall_angle
fn corner(which: usize, wmode: u8, seenv: u8, outer: u8, inner: u8) -> usize {
    let shown = match wmode {
        0 => true,
        WM_C_OUTER => seenv & outer != 0,
        WM_C_INNER => seenv & !inner != 0,
        _ => false,
    };
    if shown {
        which
    } else {
        S_stone
    }
}

/// C's rows of `cross_matrix`, by the solid quarter: what a crosswall that
/// was rotated to have its rock at the bottom right looks like, by the
/// columns `C_trcorn, C_brcorn, C_blcorn, C_tlwall, C_tuwall`.
// C: display.c cross_matrix
const C_BL: [usize; 5] = [S_brcorn, S_blcorn, S_tlcorn, S_tuwall, S_trwall];
const C_TL: [usize; 5] = [S_blcorn, S_tlcorn, S_trcorn, S_trwall, S_tdwall];
const C_TR: [usize; 5] = [S_tlcorn, S_trcorn, S_brcorn, S_tdwall, S_tlwall];
const C_BR: [usize; 5] = [S_trcorn, S_brcorn, S_blcorn, S_tlwall, S_tuwall];

// C: display.c wall_angle
fn crosswall(wmode: u8, seenv: u8) -> usize {
    match wmode {
        0 => finished_crosswall(seenv),
        WM_X_TL => solid_quarter(C_TL, seenv.rotate_right(4)),
        WM_X_TR => solid_quarter(C_TR, seenv.rotate_right(6)),
        WM_X_BL => solid_quarter(C_BL, seenv.rotate_right(2)),
        WM_X_BR => solid_quarter(C_BR, seenv),
        WM_X_TLBR => match () {
            _ if only(seenv, SV1 | SV2 | SV3) => S_blcorn,
            _ if only(seenv, SV5 | SV6 | SV7) => S_trcorn,
            _ if only(seenv, SV0 | SV4) => S_stone,
            _ => S_crwall,
        },
        WM_X_BLTR => match () {
            _ if only(seenv, SV0 | SV1 | SV7) => S_brcorn,
            _ if only(seenv, SV3 | SV4 | SV5) => S_tlcorn,
            _ if only(seenv, SV2 | SV6) => S_stone,
            _ => S_crwall,
        },
        _ => S_stone,
    }
}

/// A crosswall with no rock in its quarters.
// C: display.c wall_angle
fn finished_crosswall(seenv: u8) -> usize {
    // seen from no side but these three, and from more than one corner
    let from = |a: u8, mid: u8, b: u8| {
        seenv & !(a | mid | b) == 0 && (seenv & mid != 0 || seenv == (a | b))
    };
    match seenv {
        SV0 => S_brcorn,
        SV2 => S_blcorn,
        SV4 => S_tlcorn,
        SV6 => S_trcorn,
        _ if from(SV0, SV1, SV2) => S_tuwall,
        _ if from(SV2, SV3, SV4) => S_trwall,
        _ if from(SV4, SV5, SV6) => S_tdwall,
        _ if from(SV6, SV7, SV0) => S_tlwall,
        _ => S_crwall,
    }
}

/// `do_crwall`: a crosswall with rock in its bottom right quarter.
// C: display.c wall_angle
fn solid_quarter(row: [usize; 5], seenv: u8) -> usize {
    let [trcorn, brcorn, blcorn, tlwall, tuwall] = row;
    if seenv == SV4 {
        return S_stone;
    }
    let seenv = seenv & !SV4; // strip SV4
    let any = |bits: u8| seenv & bits != 0;
    if seenv == SV0 {
        brcorn
    } else if any(SV2 | SV3) {
        match () {
            _ if any(SV5 | SV6 | SV7) => S_crwall,
            _ if any(SV0 | SV1) => tuwall,
            _ => blcorn,
        }
    } else if any(SV5 | SV6) {
        match () {
            _ if any(SV1) => S_crwall, // C tests SV2 and SV3 too, which are not set here
            _ if any(SV0 | SV7) => tlwall,
            _ => trcorn,
        }
    } else if any(SV1) {
        match any(SV7) {
            true => S_crwall,
            false => tuwall,
        }
    } else if any(SV7) {
        tlwall
    } else {
        S_crwall // C: impossible("wall_angle: bottom of crwall check")
    }
}

#[cfg(test)]
#[path = "angle_tests.rs"]
mod tests;
