//! The lines of what monsters do (M5a): `gear` for what they wear and wield,
//! `meal` for what they pick up and eat.

mod gear;
mod meal;

pub use gear::{ArtiLight, MonGender, MonHand, Shines, Welded};
pub use meal::{Fading, MealGift, MealSound};
