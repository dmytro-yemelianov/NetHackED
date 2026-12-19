//! The lines of what monsters do (M5a), one file per lane: `create` for a
//! monster that comes into being, `gear` for what they wear and wield, `meal`
//! for what they pick up and eat, `turn` for their turn, `pets` for pets,
//! `fight` for monsters against monsters and for what the hero finds when she
//! attacks or searches; `hit` for the helpers of the monsters' attacks (M5b); `throw` for missiles,
//! knockback and hurtling (M5b); `damage` for the elements, erosion and afflictions of their
//! attacks (M5b); `ray` for the ray, the breath and explosions (M5b); `grab` for thieves (M5b);
//! `engulf` for engulfing, gazes and passive answers (M5b); `muse` for the items monsters use (M5b);
//! `minion` for demons and minions and `seduce` for a foocubus (M5b).

mod cast;
mod create;
mod damage;
mod death;
mod engulf;
mod fight;
mod gear;
mod grab;
mod hit;
mod meal;
mod minion;
mod misc;
mod muse;
mod pets;
mod ray;
mod seduce;
mod throw;
mod travel;
mod turn;
mod wizard;

pub use cast::{CastLine, InsectsSeen, SpellAim};
pub use create::Near;
pub use damage::{Element, Erosion, Holder, OnFire};
pub use death::{Burst, BurstSound, DoorSmash, GolemEnd, Growth};
pub use engulf::{Blast, BreakTrail, EngulfLine, Engulfer, Felt};
pub use fight::{Futile, MimicLook};
pub use gear::{ArtiLight, MonGender, MonHand, Shines, Welded};
pub use hit::{GrabTarget, HiddenUnder, HitVerb, Lunge, MmVerb, Smile, SwingVerb, WildMiss};
pub use meal::{Fading, MealGift, MealSound};
pub use minion::Environ;
pub use muse::{Escape, Healed, MuseSound};
pub use pets::{AnimalNoise, Reflector, HALLU_SOUNDS};
pub use ray::ZhituLine;
pub use seduce::{Endearment, NightLine, TakeOffWhy};
pub use turn::{DoorChange, Draft, InLava, Locks, Sense, Stop};
