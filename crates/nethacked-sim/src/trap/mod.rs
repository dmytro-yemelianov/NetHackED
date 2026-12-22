//! The lane of T1 and T2 and T3, and the helpers of all traps (H0).

mod avoid;
mod dotrap;
mod effects;
mod fall;
mod held;
mod hit;
mod immune;
mod landmine;
mod launch;
mod make;
mod pit;
pub(crate) mod pits;
mod rescue;
mod web;
mod web_fight;

pub(crate) use make::undestroyable_trap;

#[cfg(all(test, feature = "oracle"))]
mod caller_tests;
#[cfg(all(test, feature = "oracle"))]
mod pit_tests;
#[cfg(all(test, feature = "oracle"))]
mod tests;
#[cfg(all(test, feature = "oracle"))]
mod web_tests;
