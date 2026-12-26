//! Ranged combat.

/// Resolves whether a fired projectile breaks upon impact.
/// `break_prob` is the percentage chance of breaking (0-100).
/// `roll` is a random value (0-99).
/// Returns `true` if destroyed, `false` if it drops to the floor.
pub fn resolve_projectile_impact(break_prob: u8, roll: u8) -> bool {
    roll < break_prob
}
