//! The lane of T1 and T2 and T3, and the helpers of all traps (H0).

mod avoid;
mod dotrap;
pub(crate) mod effects;
mod fall;
mod field;
mod fire;
mod floor;
mod held;
mod hit;
mod immune;
pub(crate) mod landmine;
pub(crate) mod launch;
mod magic;
mod make;
pub(crate) mod parts;
mod pit;
pub(crate) mod pits;
mod rescue;
mod roll;
mod rust;
mod shoot;
pub(crate) mod statue;
mod web;
pub(crate) mod web_fight;

pub(crate) use make::undestroyable_trap;

#[cfg(all(test, feature = "oracle"))]
mod caller_tests;
#[cfg(all(test, feature = "oracle"))]
mod effect_tests;
#[cfg(all(test, feature = "oracle"))]
mod gate_tests;
#[cfg(all(test, feature = "oracle"))]
mod pit_tests;
#[cfg(all(test, feature = "oracle"))]
mod roll_tests;
#[cfg(all(test, feature = "oracle"))]
mod statue_tests;
#[cfg(all(test, feature = "oracle"))]
mod tests;
#[cfg(all(test, feature = "oracle"))]
mod web_tests;
