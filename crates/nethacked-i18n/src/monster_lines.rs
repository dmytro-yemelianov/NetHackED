//! The lines of what monsters do (M5a, M5b), one file per lane. The module list below is one line per
//! module, each with what it holds, so that two lanes that add a module merge without a conflict
//! (`.gitattributes`: `merge=union`); no prose here names the modules.

mod create; // a monster that comes into being
mod damage; // the elements, erosion and afflictions of attacks (M5b)
mod death; // a monster that dies
mod fight; // monsters against monsters; what the hero finds when she attacks or searches
mod gear; // what monsters wear and wield
mod grab; // thieves (M5b)
mod hit; // the helpers of the monsters' attacks (M5b)
mod meal; // what monsters pick up and eat
mod pets; // pets
mod ray; // the ray, the breath and explosions (M5b)
mod throw; // missiles, knockback and hurtling (M5b)
mod travel; // how monsters travel
mod turn; // a monster's turn

pub use create::Near;
pub use damage::{Element, Erosion, Holder, OnFire};
pub use death::{Burst, BurstSound, DoorSmash, GolemEnd, Growth};
pub use fight::{Futile, MimicLook};
pub use gear::{ArtiLight, MonGender, MonHand, Shines, Welded};
pub use hit::{GrabTarget, HiddenUnder, HitVerb, Lunge, MmVerb, Smile, SwingVerb, WildMiss};
pub use meal::{Fading, MealGift, MealSound};
pub use pets::{AnimalNoise, Reflector, HALLU_SOUNDS};
pub use ray::ZhituLine;
pub use turn::{DoorChange, Draft, InLava, Locks, Sense, Stop};
