//! Weight of a corpse stack (C mkobj.c:1956).

/// C mkobj.c:1956 corpse weight clips its long product to LARGEST_INT
/// (32767, explicitly defined in include/global.h:135).
pub fn corpse_stack_weight(body_weight: u32, quantity: u32) -> u32 {
    (u64::from(body_weight) * u64::from(quantity)).min(32767) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corpse_weight_c_largest_int_boundaries() {
        for (body, quantity, expected) in [
            (20000, 2, 32767),
            (32766, 1, 32766),
            (32767, 1, 32767),
            (32768, 1, 32767),
            (u32::MAX, 1, 32767),
            (u32::MAX, u32::MAX, 32767),
            (0, u32::MAX, 0),
            (u32::MAX, 0, 0),
        ] {
            assert_eq!(corpse_stack_weight(body, quantity), expected);
        }
    }
}
