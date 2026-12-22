//! The lane of T1 and T2 and T3, and the helpers of all traps (H0).

mod dotrap;
mod effects;
mod hit;
mod immune;
mod launch;
mod make;
pub(crate) mod pits;
mod rescue;

pub(crate) use make::undestroyable_trap;

#[cfg(all(test, feature = "oracle"))]
mod caller_tests;
#[cfg(all(test, feature = "oracle"))]
mod tests;
