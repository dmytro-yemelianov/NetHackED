use std::collections::VecDeque;
use std::sync::Arc;

use nethacked_arena::{ActorId, EntityArena, ItemId};
use nethacked_core::{energy::SchedulerState, SpellKind};
use nethacked_data::ruleset::{Ruleset, RulesetRef};
use nethacked_data::{CharacterConfig, ItemKindId, MonsterSpeciesId, RoleId};
use nethacked_dungeon::DungeonLevel;
#[cfg(test)]
use nethacked_types::Buc;
use nethacked_types::{Coord, ItemClass};
/// Constitution used for starvation thresholds (`eat.c:3437`); the sim has no
/// Con attribute yet, so every hero uses this documented default.
pub const DEFAULT_PLAYER_CON: i32 = 10;

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::events::GameEvent;

mod hero_ctx;
mod losehp;
mod new_game;
mod save;
mod starting;

pub use hero_ctx::{HeroRooms, MklevGlobals, MoveContext, NhRect};
pub use losehp::*;

/// Stored state of a dungeon level when player travels to other floors.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredLevel {
    pub level: DungeonLevel,
    pub monsters: Vec<(nethacked_arena::ActorId, nethacked_arena::ActorRecord)>,
    pub items: Vec<(ItemId, nethacked_arena::ItemRecord)>,
    /// C `save_regions`' "region-tmstamp": `svm.moves` when the hero left,
    /// from which `rest_regions` ages the level's regions.
    pub tmstamp: u64,
}

pub use crate::exercise::StrExerciseOutcome;
pub(crate) use crate::exercise::{exercise_str_abuse_parts, hero_encumbrance_parts};

fn default_ruleset() -> Arc<Ruleset> {
    Ruleset::vanilla()
}

fn default_objects() -> crate::obj_classes::ObjClasses {
    crate::obj_classes::ObjClasses::new(&default_ruleset())
}

fn default_ident() -> u32 {
    2
}

/// C `u_init.c:1375`: `gl.lastinvnr = 51`.
fn default_lastinvnr() -> u8 {
    51
}

/// C's default `flags.discosort` (options.c): by order of discovery.
fn default_discosort() -> char {
    'o'
}

fn default_ruleset_ref() -> RulesetRef {
    RulesetRef::vanilla()
}

/// Error returned when loading a simulation save fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    Json(String),
    RulesetMismatch {
        expected: Box<RulesetRef>,
        found: Box<RulesetRef>,
    },
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Json(msg) => write!(f, "JSON load error: {msg}"),
            LoadError::RulesetMismatch { expected, found } => {
                write!(
                    f,
                    "Ruleset mismatch: expected {expected:?}, found {found:?}"
                )
            }
        }
    }
}

impl std::error::Error for LoadError {}

/// The complete, deterministic game simulation world.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimulationWorld {
    #[serde(skip, default = "default_ruleset")]
    pub ruleset: Arc<Ruleset>,
    #[serde(default = "default_ruleset_ref")]
    pub ruleset_ref: RulesetRef,
    pub level: DungeonLevel,
    pub levels: Vec<DungeonLevel>,
    pub current_branch: nethacked_types::BranchId,
    pub stored_levels: Vec<((nethacked_types::BranchId, usize), StoredLevel)>,
    pub depth: usize,
    pub arena: EntityArena,
    pub player_id: ActorId,
    /// C's worn slots and `u.twoweap` (worn.c); read through the accessors.
    #[serde(default)]
    pub(crate) worn: crate::worn::Worn,
    pub scheduler: SchedulerState,
    /// Modern saves always emit the owner, including explicit empty/cancelled
    /// queues. Absent legacy scheduling migration remains a separate step.
    #[serde(default)]
    pub object_timers: crate::object_timers::ObjectTimerQueue,
    pub player_gold: u32,
    pub player_nutrition: i32,
    pub player_pw: u32,
    pub player_max_pw: u32,
    pub known_spells: Vec<(SpellKind, u32)>,
    pub divine_state: nethacked_types::DivineState,
    pub divine_protection: u32,
    /// Temple priest `cheapskate_count` (C `priest.c:562`); one counter for all priests.
    #[serde(default)]
    pub priest_cheapskate: u32,
    pub player_luck: i32,
    pub hero: nethacked_types::Hero,
    pub locale: nethacked_types::Locale,
    pub bones_storage: Vec<nethacked_types::BonesData>,
    /// What C keeps beside the level's bubbles (mkmaze.c).
    #[serde(default, skip_serializing_if = "crate::mkmaze::WaterState::is_default")]
    pub water: crate::mkmaze::WaterState,
    #[serde(default)]
    pub ritual_progress: nethacked_core::RitualProgress,
    #[serde(default)]
    pub vibrating_square: Option<Coord>,
    #[serde(default)]
    pub quest_state: nethacked_core::QuestState,
    #[serde(default)]
    pub alignment_record: i32,
    /// Hero race (C `gu.urace`), used by `peace_minded`'s race rules
    /// (`race_peaceful`/`race_hostile`, makemon.c:2283-2286).
    #[serde(default)]
    pub hero_race: nethacked_data::RaceId,
    /// C `context.mysteryforce`: decay counter of the Mysterious Force
    /// (`do.c:1543,1563`); grows by `rn2(diff + 2)` each time it triggers.
    #[serde(default)]
    pub mysterious_force_count: u32,
    #[serde(default)]
    pub role_name: String,
    /// Config identity; old saves retain omission and decode their stored identifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_id: Option<RoleId>,
    #[serde(default = "default_rng")]
    pub rng: ChaCha8Rng,
    pub seed: u64,
    /// The newest events, `max_event_log_len` at most: the oldest leaves at
    /// the front.
    pub event_log: VecDeque<GameEvent>,
    #[serde(default)]
    pub max_event_log_len: Option<usize>,
    #[serde(default)]
    pub genocide_registry: nethacked_types::GenocideRegistry,
    #[serde(default)]
    pub conducts: nethacked_types::ConductTracker,
    /// Hero attributes and experience (C `u.acurr`, `u.uexp`, `u.uhpinc`).
    #[serde(default)]
    pub progress: crate::progress::HeroProgress,
    /// C `u.umoney0`, `u.umortality`, `mvitals[].died` and the end of the game.
    #[serde(default)]
    pub ending: crate::end::EndState,
    /// C's turn-loop context: seer turn, count, debug flags.
    #[serde(default)]
    pub moveloop: crate::moveloop::MoveLoop,
    /// C `u.uprops[]`: the hero's properties (monsters keep `Intrinsics`).
    #[serde(default)]
    pub hero_props: crate::props::HeroProps,
    /// C's mutable `objects[]` and `disco[]`: the shuffled looks, names known
    /// and discoveries of this game (read through `oc_*`).
    #[serde(default = "default_objects")]
    pub objects: crate::obj_classes::ObjClasses,
    /// C `svc.context.ident`: the next object number, from 2 (`newgame`,
    /// allmain.c:773; id 1 is `youmonst`). G1 adds `next_ident()`, its one owner.
    #[serde(default = "default_ident")]
    pub ident: u32,
    /// C `gl.lastinvnr` (decl.h:536): the index of the last inventory letter
    /// handed out, 0 to 51; `u_init` leaves it at 51 (u_init.c:1375), so the
    /// next letter tried is 'a'.
    #[serde(default = "default_lastinvnr")]
    pub lastinvnr: u8,
    /// C `gp.pickup_encumbrance` (decl.h:781): the encumbrance after the
    /// previous object of one multiple pickup.
    #[serde(default)]
    pub pickup_encumbrance: u8,
    /// The question the hero must answer before anything else (see
    /// [`crate::question`]); `None` while the game takes commands.
    #[serde(default)]
    pub pending: Option<crate::question::PendingQuestion>,
    /// C `flags.discosort` (flag.h:104): the order of the `\` list, one of
    /// `o`, `s`, `c`, `a`.
    #[serde(default = "default_discosort")]
    pub discosort: char,
    /// C `mvitals[].born` (the species with a C id): how many were made.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub births: std::collections::BTreeMap<MonsterSpeciesId, u8>,
    /// C `mvitals[].mvflags & G_EXTINCT`: a unique species gets it also from
    /// a birth that is not counted.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub extinct: std::collections::BTreeSet<MonsterSpeciesId>,
    /// C `migrating_mons`, the newest first (C `relmon` puts it at the head).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub migrating: Vec<crate::mon_types::MigratingMon>,
    /// C `gk.kickedloc`: set by `handle_kick`, cleared after the hero's step
    /// (hack.c:2708) and after any other command that takes time (cmd.c:3824).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kickedloc: Option<Coord>,
    /// C `svc.context.startingpet_mid`: the `m_id` of the pet of the start.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub startingpet_mid: u32,
    /// C `gi.in_mklev`: a level is being made. `birthplace()` reads it.
    #[serde(skip)]
    pub in_mklev: bool,
    /// C `u.urooms`, `u.ushops`, `u.uinvault` and the travel goal (X1).
    #[serde(default, skip_serializing_if = "HeroRooms::is_default")]
    pub hero_rooms: HeroRooms,
    /// C `context.run` and the rest of the moving context (X1).
    #[serde(default, skip_serializing_if = "MoveContext::is_default")]
    pub move_ctx: MoveContext,
    /// C's globals of level making and rect.c (X1).
    #[serde(default, skip_serializing_if = "MklevGlobals::is_default")]
    pub mklev_globals: MklevGlobals,
    /// C `svd.dungeons`, `svb.branches`, `svs.sp_levchn`, `svd.dungeon_topology`, `svt.tune` and
    /// `svm.mapseenchn`; empty until `init_dungeons` (X1).
    #[serde(default, skip_serializing_if = "crate::dungeon::Dungeon::is_default")]
    pub dungeon: crate::dungeon::Dungeon,
    /// `gl.lev_message`: what `des.message` said, until the hero arrives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lev_message: Option<String>,
    /// C `svc.context.achieveo`: the prizes of the Mines and Sokoban.
    #[serde(default, skip_serializing_if = "crate::splev::Achieveo::is_default")]
    pub achieveo: crate::splev::Achieveo,
    /// The level in the making, the interpreter's host state; not saved.
    #[serde(skip)]
    pub making: Option<Box<crate::splev::LevelMaking>>,
    /// What the hero sees for the moment; not saved, stale by default.
    #[serde(skip)]
    pub vision: crate::sight::Vision,
    #[serde(skip)]
    pub(crate) fresh: crate::sight::Fresh,
    /// C `struct you`: how far the hero sees, and what holds her.
    #[serde(default, skip_serializing_if = "crate::sight::HeroPlight::is_default")]
    pub plight: crate::sight::HeroPlight,
    /// C's globals of the monsters' attacks (`gm.m_using`, `iflags.last_msg`, ...).
    #[serde(
        default,
        skip_serializing_if = "crate::attack_state::AttackGlobals::is_default"
    )]
    pub attack: crate::attack_state::AttackGlobals,
    /// C `wheads`, `wtails` and `wgrowtime`: the long worms of this level.
    #[serde(default, skip_serializing_if = "crate::worm::Worms::is_default")]
    pub worms: crate::worm::Worms,
    /// The long worms of the levels the hero is not on, by level (as `stored_levels`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stored_worms: Vec<((nethacked_types::BranchId, usize), crate::worm::Worms)>,
    /// What C keeps from one command to the next (`migrating_objs`,
    /// `u.utotype`, `context.digging`, `xlock`).
    #[serde(
        default,
        skip_serializing_if = "crate::carry_over::CarryOver::is_default"
    )]
    pub carry: crate::carry_over::CarryOver,
    /// C draws and raw draws a replay takes instead of `rng` (oracle tests; never saved).
    #[cfg(feature = "oracle")]
    #[serde(skip)]
    pub(crate) replay: crate::oracle::Replay,
}

fn is_zero_u32(value: &u32) -> bool {
    *value == 0
}

/// The sim's fallback starting alignment record when a role definition is missing
/// (C starts at `urole.initrecord`, attrib.c:1094; roles default to 10).
pub const INITIAL_ALIGNMENT_RECORD: i32 = 10;

/// Default maximum length of the sliding window for `event_log` (prevents unbounded memory growth).
pub const DEFAULT_MAX_EVENT_LOG_LEN: usize = 10_000;

pub fn default_rng() -> ChaCha8Rng {
    ChaCha8Rng::seed_from_u64(0)
}

impl SimulationWorld {
    /// Owned geography/vitals context for initialized corpse births. Generation
    /// and gameplay share selection facts; only in_mklev changes rot timing.
    pub(crate) fn item_birth_context(
        &self,
        branch: nethacked_types::BranchId,
        depth: usize,
        in_mklev: bool,
    ) -> (
        nethacked_data::containers::ContainerContext,
        nethacked_data::generation::MonsterGenContext,
    ) {
        let hero_level = self.arena.actors.get(self.player_id).map_or(1, |p| p.level);
        let difficulty = self.level_difficulty(branch, depth);
        (
            nethacked_data::containers::ContainerContext {
                hero_level,
                level_difficulty: difficulty as u32,
                moves: self.scheduler.turn,
                in_mklev,
            },
            self.monster_context(crate::mkobj::Birthplace {
                branch,
                depth,
                in_mklev,
            }),
        )
    }

    /// The plane of the endgame the hero is on.
    pub(crate) fn monster_spawn_context(&self) -> nethacked_data::monsters::MonsterSpawnContext {
        use nethacked_types::EndgamePlane as P;
        let planes = [
            (self.is_airlevel(), P::Air),
            (self.is_firelevel(), P::Fire),
            (self.is_earthlevel(), P::Earth),
            (self.is_waterlevel(), P::Water),
            (self.in_endgame(), P::Astral),
        ];
        nethacked_data::monsters::MonsterSpawnContext {
            endgame_plane: planes.iter().find(|p| p.0).map(|p| p.1),
        }
    }

    /// Default maximum length of the sliding window for `event_log` (prevents unbounded memory growth).
    pub const DEFAULT_MAX_EVENT_LOG_LEN: usize = DEFAULT_MAX_EVENT_LOG_LEN;

    pub(crate) fn actor_is_genocided(&self, name: &str) -> bool {
        let lower = name.to_lowercase();
        let class = self.ruleset.monster_class_of(name);
        self.genocide_registry.genocided_species.contains(&lower)
            || class
                .map(|c| self.genocide_registry.genocided_classes.contains(&c))
                .unwrap_or(false)
    }

    /// Returns the current coordinate of the player character.
    pub fn hero_coord(&self) -> Coord {
        self.arena
            .actors
            .get(self.player_id)
            .map(|a| a.coord)
            .unwrap_or(Coord::new_unchecked(1, 1))
    }

    /// Set active locale for game event text and logging.
    pub fn set_locale(&mut self, locale: nethacked_types::Locale) {
        self.locale = locale;
    }

    /// Retrieve active locale.
    pub fn get_locale(&self) -> nethacked_types::Locale {
        self.locale
    }

    /// Initialize a new deterministic simulation world from a seed with default character.
    pub fn new_with_seed(seed: u64) -> Self {
        Self::new_with_character(seed, CharacterConfig::default())
    }

    /// C dozap's end (zap.c:2677-2679): a wand zapped below zero charges
    /// turns to dust and is used up (on the bill, if it is unpaid).
    // C: zap.c dozap
    pub fn finalize_wand_lifetime(
        &mut self,
        survivor: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(id) = survivor.filter(|&id| self.arena.items.contains_key(id)) else {
            return;
        };
        if self.arena.items[id].enchantment < 0 {
            self.turns_to_dust(id, events);
            self.useupall(id);
        }
    }

    /// Clear represented references after the rot callback removes an item.
    /// Full shop bills/mextra and unowned C object references remain separate.
    pub(crate) fn forget_rot_corpse_references(&mut self, id: ItemId) {
        self.setnotworn(id);
        self.remove_destroyed_item_equipment(id);
    }

    /// Append game events to the event log, maintaining a sliding window limit if configured.
    pub fn record_events(&mut self, events: &[GameEvent]) {
        self.lines_told(events);
        self.event_log.extend(events.iter().cloned());
        let cap = self
            .max_event_log_len
            .unwrap_or(Self::DEFAULT_MAX_EVENT_LOG_LEN);
        if self.event_log.len() > cap {
            let excess = self.event_log.len() - cap;
            self.event_log.drain(0..excess);
        }
    }

    /// Find actor occupying a specific coordinate, or the long worm with a segment of its tail there.
    pub fn actor_at(&self, coord: Coord) -> Option<ActorId> {
        let mut actors = self.arena.actors.iter();
        let here = actors
            .find(|(_, a)| a.coord == coord && !a.is_dead && !crate::mtravel::is_migrating(a))
            .map(|(id, _)| id);
        here.or_else(|| self.worm_tail_at(coord))
    }

    /// Luck timeout period in turns for the hero's current state (C `timeout.c:595-620`).
    ///
    /// The Amulet of Yendor must be carried. `divine_state` has no god-anger field yet,
    /// so `god_angry` is always false (documented limitation).
    pub fn luck_timeout_period(&self) -> u64 {
        nethacked_core::luck_decay_period(self.hero_has_amulet(), false)
    }

    /// Progress one tick of luck decay based on carried luckstone (C `timeout.c:595-620`).
    ///
    /// Base luck is 0: moon phase / Friday 13th are not tracked.
    pub fn tick_luck_decay(&mut self) {
        let luckstone = self.invent().into_iter().find_map(|iid| {
            self.arena
                .items
                .get(iid)
                .filter(|it| self.otyp_of(it) == Some(ItemKindId::LUCKSTONE))
                .map(|it| it.buc)
        });
        self.player_luck = nethacked_core::mines::step_luck_decay(self.player_luck, 0, luckstone);
    }

    /// C `losehp(amount, cause, ...)` (hack.c) on the hero: "You die..." and
    /// the end at 0 HP. A cause with its own article is `KILLED_BY`.
    pub fn damage_player(&mut self, amount: u32, cause: &str) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let n = i32::try_from(amount).unwrap_or(i32::MAX);
        let killer = self.poison_killer(cause);
        self.losehp(n, killer, &mut events);
        events
    }
}

pub(crate) fn say(events: &mut Vec<GameEvent>, text: &str) {
    events.push(GameEvent::LogMessage {
        text: text.to_string(),
    });
}

/// F-EQ03-14 (ruling R4): the free losehp seam must stay state-identical to
/// `damage_hero` (pub(crate), hence in-crate), events equal except the seam's
/// English "You die..." on unpolymorphed death.
#[cfg(test)]
mod eq03_losehp_differential_tests;

/// F-B1PRE-14: the split-borrow HE02 parts form and tier helper used by the
/// wand-backfire tail match the accepted World methods (outcome, progress,
/// RNG, events) on every path, incl. every `encumber_msg` newcap arm in both
/// directions.
#[cfg(test)]
mod b1_pre_exercise_parts_tests;
