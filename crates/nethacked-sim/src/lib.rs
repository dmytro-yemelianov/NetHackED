//! Complete, deterministic simulation engine for NetHackED.

pub mod actions;
mod ad_effects;
mod afflict;
mod altar;
pub mod attack_state;
pub mod attributes;
pub mod billing;
pub mod bones;
pub mod combat;
mod corpse_revival;
mod difficulty;
mod discoveries;
pub mod eat;
pub mod elements;
pub mod end;
mod engulf;
pub mod events;
mod exercise;
mod experience;
mod explode;
pub mod fmon;
pub mod helpless;
mod hunger;
mod identify;
mod invent;
mod item_lifetime;
#[cfg(all(test, feature = "oracle"))]
mod k1_closeout_tests;
mod killer;
mod lregion;
pub mod makemon;
mod mattack;
mod mcastu;
pub mod mdeath;
mod memory;
pub mod mgear;
mod mhitm;
pub mod mhitm_ad;
mod mhitu;
mod minion;
mod missile;
mod mkobj;
pub mod mon_types;
pub mod monmove;
mod monnam;
mod monster_generation;
pub mod monsters;
pub mod moveloop;
pub mod mtrap;
mod mtravel;
pub mod mturn;
mod muse;
mod music;
mod naming;
mod o_init;
pub mod obj_classes;
pub mod object_timers;
mod objnam;
pub mod occupation;
#[cfg(feature = "oracle")]
pub mod oracle;
#[cfg(feature = "owner-runtime")]
pub mod owner_persistence;
mod pager;
pub mod peace;
mod pets;
mod pickup;
mod placement;
mod pline;
pub mod progress;
pub mod props;
pub mod question;
mod ray;
mod rng;
mod seduce;
pub mod sight;
mod skills;
mod steal;
mod stubs;
mod throw;
mod touch;
pub mod turns;
mod u_init;
mod uhitm;
mod weapon;
mod wear;
mod were;
mod wield;
pub mod wish;
mod wizard;
pub mod world;
pub mod worm;
pub mod worn;

pub use actions::economy::EconomyLedger;
pub use actions::items::{is_fake_amulet, is_real_amulet, normalize_wish_name};
pub use actions::stairs::{clamp_mysterious_force, SANCTUM_DEPTH};
pub use attributes::{attr_text, Attr};
pub use discoveries::{DiscoClass, DiscoLine};
pub use end::{EndHow, EndState, GameEnd, Killer};
pub use events::GameEvent;
pub use invent::{
    compactify, invletter_value, AdjustSlot, InvRow, InvView, SortLoot, SplitAmount, INVLET_BASIC,
};
pub use makemon::ClassPick;
pub use moveloop::MoveLoop;
pub use mtravel::Arrival;
pub use object_timers::{
    ObjectTimer, ObjectTimerError, ObjectTimerKind, ObjectTimerQueue, ObjectTimerTarget,
};
pub use props::{HeroProps, PropWords};
pub use world::{default_rng, LoadError, SimulationWorld, StoredLevel, DEFAULT_PLAYER_CON};
pub use worn::{Worn, ALL_WORN};

// Re-exports from related crates for convenient downstream consumption
pub use nethacked_core::nutrition::hunger_of_nutrition;
pub use nethacked_core::{ActionAst, GoldUse, HungerState, SpellKind};
pub use nethacked_data::ruleset::{Ruleset, RulesetRef};
pub use nethacked_data::{
    CharacterConfig, Gender, ItemKindId, MonsterSpeciesId, RaceId, RoleId, WornMask,
};
pub use nethacked_types::{
    Alignment, Buc, Coord, Direction, DoorState, Intrinsics, ItemClass, Tile, COLNO, ROWNO,
};

mod passive_afflictions;

#[cfg(feature = "owner-runtime")]
mod passive_metabolism;
mod passive_regeneration;

#[cfg(feature = "owner-runtime")]
pub(crate) mod passive_dressing;
