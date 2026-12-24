//! Complete, deterministic simulation engine for NetHackED.

pub mod actions;
mod ad_effects;
mod afflict;
mod altar;
mod artifact;
pub mod attack_state;
pub mod attributes;
pub mod bones;
pub mod calendar;
pub mod carry_over;
pub mod combat;
mod corpse_revival;
mod detect;
mod difficulty;
mod discoveries;
pub mod dungeon;
pub mod eat;
pub mod elements;
pub mod end;
mod engrave;
mod engulf;
pub mod events;
mod exercise;
mod experience;
mod explode;
pub mod fmon;
mod grave;
pub mod helpless;
mod hunger;
mod identify;
mod invent;
mod jump;
#[cfg(all(test, feature = "oracle"))]
mod k1_closeout_tests;
mod kick;
mod killer;
mod lregion;
mod luck;
pub mod makemon;
mod mattack;
mod mcastu;
pub mod mdeath;
mod memory;
pub mod mkmap;
pub mod mkmaze;
mod rumors;
pub use memory::CLR_GRAY;
pub mod mgear;
mod mhitm;
pub mod mhitm_ad;
mod mhitu;
mod minion;
mod missile;
mod mklev;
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
mod overview;
mod pager;
pub mod peace;
mod pets;
mod pickup;
mod placement;
mod pline;
mod poly_obj;
mod polyself;
mod potion;
mod priest;
pub mod progress;
pub mod props;
pub mod question;
mod questpgr;
mod ray;
mod rng;
mod run;
mod seduce;
mod shk;
pub use shk::{COST_CONTENTS, COST_NOCONTENTS, COST_SINGLEOBJ};
pub mod ball;
mod dig;
mod fountain;
pub mod gods;
mod lock;
mod region;
mod shknam;
pub mod sight;
mod sit;
mod skills;
mod sounds;
pub mod spell;
pub mod splev;
mod steal;
mod stubs;
mod teleport;
mod terrain;
mod throw;
mod touch;
mod trap;
mod travel;
pub mod turn_rest;
pub mod turns;
mod u_init;
mod uhitm;
mod untrap;
mod vault;
pub mod walls;
mod weapon;
pub mod zap_state;
pub use weapon::{dmgval_extra, ExtraDice};
mod wear;
mod were;
mod wield;
pub mod wish;
mod wizard;
pub mod world;
pub mod worm;
pub mod worn;
mod write;

pub use actions::items::{is_fake_amulet, is_real_amulet, normalize_wish_name};
pub use attributes::{attr_text, Attr};
pub use discoveries::{DiscoClass, DiscoLine};
pub use end::{EndHow, EndState, GameEnd, Killer};
pub use events::{Flown, GameEvent};
pub use invent::here::PILE_LIMIT;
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
pub use nethacked_core::{ActionAst, GoldUse, HungerState, RunMode};
pub use nethacked_data::ruleset::{Ruleset, RulesetRef};
pub use nethacked_data::{
    CharacterConfig, Gender, ItemKindId, MonsterSpeciesId, RaceId, RoleId, WornMask,
};
pub use nethacked_types::{
    Alignment, Buc, Coord, Direction, DoorState, Intrinsics, ItemClass, Tile, COLNO, ROWNO,
};

mod passive_regeneration;
