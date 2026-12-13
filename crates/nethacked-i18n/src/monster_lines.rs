//! The lines of what monsters do (M5a), one file per lane: `create` for a
//! monster that comes into being, `gear` for what they wear and wield, `meal`
//! for what they pick up and eat, `pets` for pets.

mod create;
mod gear;
mod meal;
mod pets;

pub use create::Near;
pub use gear::{ArtiLight, MonGender, MonHand, Shines, Welded};
pub use meal::{Fading, MealGift, MealSound};
pub use pets::{AnimalNoise, Reflector, HALLU_SOUNDS};
