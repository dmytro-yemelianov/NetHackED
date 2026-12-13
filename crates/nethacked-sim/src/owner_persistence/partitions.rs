//! Detached, exhaustively partitioned native transfer state. Runtime ownership
//! is installed separately; this type never executes gameplay commands.
use crate::world::BillingState as NativeBillingState;
use crate::{GameEvent, LoadError, SimulationWorld, StoredLevel};
use nethacked_arena::{ActorId, EntityArena, ItemId};
use nethacked_core::{energy::SchedulerState, SpellKind};
use nethacked_data::{RoleId, Ruleset, RulesetRef};
use nethacked_dungeon::DungeonLevel;
use nethacked_types::Coord;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Temporary typed transfer from a completed native import. Contains nine
/// separate payloads and no World. Stored-level routing is owned by Geography;
/// the other payloads retain ordered vectors indexed by that single routing.
/// Live commands will use independently enrolled owners, never this container.
#[derive(Debug, Clone)]
pub struct NativePartitions {
    pub(super) geography: GeographyState,
    pub(super) objects: ObjectsState,
    pub(super) actors: ActorsState,
    pub(super) hero: HeroState,
    pub(super) equipment: EquipmentState,
    pub(super) billing: BillingState,
    pub(super) clock: ClockState,
    pub(super) random: RandomState,
    pub(super) session: SessionState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GeographyState {
    pub(super) level: DungeonLevel,
    pub(super) levels: Vec<DungeonLevel>,
    pub(super) current_branch: nethacked_types::BranchId,
    pub(super) depth: usize,
    pub(super) bones_storage: Vec<nethacked_types::BonesData>,
    pub(super) vibrating_square: Option<Coord>,
    pub(super) stored_keys: Vec<(nethacked_types::BranchId, usize)>,
    pub(super) stored_levels: Vec<DungeonLevel>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ObjectsState {
    pub(super) items: nethacked_arena::ItemStorage,
    pub(super) artifact_history: std::collections::BTreeSet<String>,
    pub(super) stored_items: Vec<Vec<(ItemId, nethacked_arena::ItemRecord)>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ActorsState {
    pub(super) actors: nethacked_arena::ActorStorage,
    pub(super) stored_monsters: Vec<Vec<(ActorId, nethacked_arena::ActorRecord)>>,
}

/// The parked runtime's hero: the live `Hero` and the quiver it kept before
/// M3 S2 moved the quiver to [`crate::worn::Worn`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParkedHero {
    pub hero: nethacked_types::Hero,
    pub quivered_item: Option<ItemId>,
}

impl std::ops::Deref for ParkedHero {
    type Target = nethacked_types::Hero;
    fn deref(&self) -> &Self::Target {
        &self.hero
    }
}

impl std::ops::DerefMut for ParkedHero {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.hero
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct HeroState {
    pub(super) player_id: ActorId,
    pub(super) hero: ParkedHero,
    pub(super) hero_props: crate::props::HeroProps,
    pub(super) player_nutrition: i32,
    pub(super) player_pw: u32,
    pub(super) player_max_pw: u32,
    pub(super) known_spells: Vec<(SpellKind, u32)>,
    pub(super) divine_state: nethacked_types::DivineState,
    pub(super) divine_protection: u32,
    pub(super) priest_cheapskate: u32,
    pub(super) player_luck: i32,
    pub(super) hero_race: nethacked_data::RaceId,
    pub(super) alignment_record: i32,
    pub(super) progress: crate::progress::HeroProgress,
    pub(super) genocide_registry: nethacked_types::GenocideRegistry,
    pub(super) conducts: nethacked_types::ConductTracker,
    pub(super) candelabrum_state: nethacked_core::CandelabrumState,
    pub(super) ritual_progress: nethacked_core::RitualProgress,
    pub(super) quest_state: nethacked_core::QuestState,
    pub(super) mysterious_force_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EquipmentState {
    pub(super) wielded_item: Option<ItemId>,
    pub(super) equipment: crate::actions::equipment::EquipmentState,
    /// The live worn slots at import; `into_native` lays the parked
    /// weapon, quiver, armor and amulet over them with `setworn`.
    pub(super) worn: crate::worn::Worn,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BillingState {
    pub(super) unpaid_items: Vec<(ItemId, u32)>,
    pub(super) billing: NativeBillingState,
    pub(super) player_gold: u32,
    pub(super) stored_unpaid_items: Vec<Vec<(ItemId, u32)>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ClockState {
    pub(super) scheduler: SchedulerState,
    pub(super) object_timers: crate::object_timers::ObjectTimerQueue,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RandomState {
    pub(super) rng: ChaCha8Rng,
    pub(super) seed: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SessionState {
    pub(super) ruleset_ref: RulesetRef,
    pub(super) locale: nethacked_types::Locale,
    pub(super) role_name: String,
    pub(super) role_id: Option<RoleId>,
    pub(super) event_log: Vec<GameEvent>,
    pub(super) max_event_log_len: Option<usize>,
}

impl NativePartitions {
    pub(super) fn from_native(world: SimulationWorld) -> Self {
        let SimulationWorld {
            ruleset: _,
            ruleset_ref,
            level,
            levels,
            current_branch,
            stored_levels,
            depth,
            arena,
            player_id,
            worn,
            hero_props,
            scheduler,
            object_timers,
            unpaid_items,
            billing,
            player_gold,
            player_nutrition,
            player_pw,
            player_max_pw,
            known_spells,
            divine_state,
            divine_protection,
            priest_cheapskate,
            player_luck,
            hero,
            locale,
            bones_storage,
            candelabrum_state,
            ritual_progress,
            vibrating_square,
            quest_state,
            alignment_record,
            hero_race,
            mysterious_force_count,
            role_name,
            role_id,
            rng,
            seed,
            event_log,
            max_event_log_len,
            genocide_registry,
            conducts,
            progress,
            ending: _,
            moveloop: _,
            // M4's per-game object state is not part of the parked owner partitions.
            objects: _,
            ident: _,
            lastinvnr: _,
            pickup_encumbrance: _,
            pending: _,
            discosort: _,
            // M5a X1: the monsters' world state is not in the parked partitions yet.
            births: _,
            extinct: _,
            migrating: _,
            kickedloc: _,
            startingpet_mid: _,
            in_mklev: _,
            vision: _,
            plight: _,
            #[cfg(feature = "oracle")]
                replay: _,
        } = world;
        // Exhaustive destructuring also protects arena/cached fields from loss.
        let EntityArena {
            items,
            actors,
            artifact_history,
        } = arena;
        let mut stored_keys = Vec::with_capacity(stored_levels.len());
        let mut cached_levels = Vec::with_capacity(stored_levels.len());
        let mut stored_items = Vec::with_capacity(stored_levels.len());
        let mut stored_monsters = Vec::with_capacity(stored_levels.len());
        let mut stored_unpaid_items = Vec::with_capacity(stored_levels.len());
        for (key, stored) in stored_levels {
            let StoredLevel {
                level,
                monsters,
                items,
                unpaid_items,
            } = stored;
            stored_keys.push(key);
            cached_levels.push(level);
            stored_items.push(items);
            stored_monsters.push(monsters);
            stored_unpaid_items.push(unpaid_items);
        }
        Self {
            geography: GeographyState {
                level,
                levels,
                current_branch,
                depth,
                bones_storage,
                vibrating_square,
                stored_keys,
                stored_levels: cached_levels,
            },
            objects: ObjectsState {
                items,
                artifact_history,
                stored_items,
            },
            actors: ActorsState {
                actors,
                stored_monsters,
            },
            hero: HeroState {
                player_id,
                hero: ParkedHero {
                    hero,
                    quivered_item: worn.uquiver,
                },
                hero_props,
                player_nutrition,
                player_pw,
                player_max_pw,
                known_spells,
                divine_state,
                divine_protection,
                priest_cheapskate,
                player_luck,
                hero_race,
                alignment_record,
                progress,
                genocide_registry,
                conducts,
                candelabrum_state,
                ritual_progress,
                quest_state,
                mysterious_force_count,
            },
            equipment: EquipmentState {
                wielded_item: worn.uwep,
                equipment: legacy_equipment(&worn),
                worn,
            },
            billing: BillingState {
                unpaid_items,
                billing,
                player_gold,
                stored_unpaid_items,
            },
            clock: ClockState {
                scheduler,
                object_timers,
            },
            random: RandomState { rng, seed },
            session: SessionState {
                ruleset_ref,
                locale,
                role_name,
                role_id,
                event_log,
                max_event_log_len,
            },
        }
    }

    /// Reassemble detached native compatibility state without scheduling,
    /// normalization or catchup. The host supplies its approved immutable ruleset.
    pub fn into_native(
        self,
        ruleset: Arc<Ruleset>,
        approved: &RulesetRef,
    ) -> Result<SimulationWorld, LoadError> {
        if self.session.ruleset_ref != *approved {
            return Err(LoadError::RulesetMismatch {
                expected: Box::new(approved.clone()),
                found: Box::new(self.session.ruleset_ref),
            });
        }
        let count = self.geography.stored_keys.len();
        if [
            self.geography.stored_levels.len(),
            self.objects.stored_items.len(),
            self.actors.stored_monsters.len(),
            self.billing.stored_unpaid_items.len(),
        ]
        .into_iter()
        .any(|n| n != count)
        {
            return Err(LoadError::Json(
                "owner cached routing length mismatch".into(),
            ));
        }
        let mut stored_levels = Vec::with_capacity(count);
        for ((((key, level), items), monsters), unpaid_items) in self
            .geography
            .stored_keys
            .into_iter()
            .zip(self.geography.stored_levels)
            .zip(self.objects.stored_items)
            .zip(self.actors.stored_monsters)
            .zip(self.billing.stored_unpaid_items)
        {
            stored_levels.push((
                key,
                StoredLevel {
                    level,
                    items,
                    monsters,
                    unpaid_items,
                },
            ));
        }
        let parked = (
            self.equipment.wielded_item,
            self.hero.hero.quivered_item,
            self.equipment.equipment,
        );
        let objects = crate::obj_classes::ObjClasses::new(&ruleset);
        let mut world = SimulationWorld {
            ruleset,
            stored_levels,
            arena: EntityArena {
                items: self.objects.items,
                actors: self.actors.actors,
                artifact_history: self.objects.artifact_history,
            },
            level: self.geography.level,
            levels: self.geography.levels,
            current_branch: self.geography.current_branch,
            depth: self.geography.depth,
            bones_storage: self.geography.bones_storage,
            vibrating_square: self.geography.vibrating_square,
            player_id: self.hero.player_id,
            hero: self.hero.hero.hero,
            hero_props: self.hero.hero_props,
            player_nutrition: self.hero.player_nutrition,
            player_pw: self.hero.player_pw,
            player_max_pw: self.hero.player_max_pw,
            known_spells: self.hero.known_spells,
            divine_state: self.hero.divine_state,
            divine_protection: self.hero.divine_protection,
            priest_cheapskate: self.hero.priest_cheapskate,
            player_luck: self.hero.player_luck,
            hero_race: self.hero.hero_race,
            alignment_record: self.hero.alignment_record,
            progress: self.hero.progress,
            genocide_registry: self.hero.genocide_registry,
            conducts: self.hero.conducts,
            candelabrum_state: self.hero.candelabrum_state,
            ritual_progress: self.hero.ritual_progress,
            quest_state: self.hero.quest_state,
            mysterious_force_count: self.hero.mysterious_force_count,
            worn: self.equipment.worn,
            unpaid_items: self.billing.unpaid_items,
            billing: self.billing.billing,
            player_gold: self.billing.player_gold,
            scheduler: self.clock.scheduler,
            object_timers: self.clock.object_timers,
            rng: self.random.rng,
            seed: self.random.seed,
            ruleset_ref: self.session.ruleset_ref,
            locale: self.session.locale,
            role_name: self.session.role_name,
            role_id: self.session.role_id,
            event_log: self.session.event_log,
            max_event_log_len: self.session.max_event_log_len,
            ending: Default::default(),
            moveloop: Default::default(),
            objects,
            ident: 2,
            lastinvnr: 51,
            pickup_encumbrance: 0,
            pending: None,
            discosort: 'o',
            births: Default::default(),
            extinct: Default::default(),
            migrating: Default::default(),
            kickedloc: None,
            startingpet_mid: 0,
            in_mklev: false,
            vision: Default::default(),
            plight: Default::default(),
            #[cfg(feature = "oracle")]
            replay: Default::default(),
        };
        lay_parked_worn(&mut world, parked);
        Ok(world)
    }
}

/// The legacy armor list, worn amulet and dressing of `worn`.
fn legacy_equipment(worn: &crate::worn::Worn) -> crate::actions::equipment::EquipmentState {
    use nethacked_core::ac::ArmorSlot as S;
    let slots = [
        S::Suit,
        S::Cloak,
        S::Helmet,
        S::Shield,
        S::Gloves,
        S::Boots,
        S::Shirt,
    ];
    crate::actions::equipment::EquipmentState {
        armor: slots
            .into_iter()
            .filter_map(|s| Some((s, worn.worn_in(s)?)))
            .collect(),
        dressing: worn.dressing().cloned(),
        amulet: worn.uamul,
    }
}

/// `setworn` each slot the parked runtime holds where it differs from the
/// imported `Worn`; the rings, swap weapon and blindfold stay as imported.
fn lay_parked_worn(
    world: &mut SimulationWorld,
    (uwep, uquiver, legacy): (
        Option<ItemId>,
        Option<ItemId>,
        crate::actions::equipment::EquipmentState,
    ),
) {
    use nethacked_core::ac::ArmorSlot as S;
    use nethacked_data::WornMask;
    let slots = [
        S::Suit,
        S::Cloak,
        S::Helmet,
        S::Shield,
        S::Gloves,
        S::Boots,
        S::Shirt,
    ];
    let mut want: Vec<(WornMask, Option<ItemId>)> = slots
        .into_iter()
        .map(|s| (crate::worn::armor_mask(s), legacy.worn(s)))
        .collect();
    want.extend([
        (WornMask::W_WEP, uwep),
        (WornMask::W_QUIVER, uquiver),
        (WornMask::W_AMUL, legacy.amulet),
    ]);
    for (mask, obj) in want {
        if world.worn().slot(mask) != obj {
            world.setworn(obj, mask);
        }
    }
    world.set_dressing(legacy.dressing);
}

#[cfg(test)]
mod tests;
