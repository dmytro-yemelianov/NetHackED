//! The lane of T1 and T2 and T3, and the helpers of all traps (H0).

mod dotrap;
mod effects;
mod field;
mod fire;
mod floor;
mod hit;
mod immune;
mod launch;
mod magic;
mod make;
pub(crate) mod parts;
pub(crate) mod pits;
mod rescue;
mod rust;
mod shoot;

pub(crate) use make::undestroyable_trap;

#[cfg(all(test, feature = "oracle"))]
mod caller_tests;
#[cfg(all(test, feature = "oracle"))]
mod effect_tests;
#[cfg(all(test, feature = "oracle"))]
mod tests;
