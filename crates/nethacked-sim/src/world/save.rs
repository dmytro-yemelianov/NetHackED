//! The save: writing a world, reading it back and the native import.

use super::*;

impl SimulationWorld {
    /// Serialize the simulation state to JSON string.
    pub fn to_save_json(&self) -> Result<String, serde_json::Error> {
        let mut snapshot = self.clone_to_save();
        snapshot.register_existing_artifacts();
        snapshot.reconcile_object_timers();
        serde_json::to_string(&snapshot)
    }

    /// Deserialize a saved simulation world, validating ruleset reference compatibility.
    pub fn from_save_json(
        json: &str,
        rs: Arc<Ruleset>,
        rref: &RulesetRef,
    ) -> Result<Self, LoadError> {
        // Keep the legacy acceptance contract, including no post-catchup
        // rejection. The bounded owner boundary additionally revalidates.
        Ok(Self::prepare_native_import(json, rs, rref)?.catch_up_native_import())
    }

    /// Compatibility decoder only: preserve native serde policies and error order.
    /// Queue validation is structural and needs no restored item tags. These
    /// native checks precede normalization; no registry migration runs here.
    pub(crate) fn decode_native_import(
        json: &str,
        rs: Arc<Ruleset>,
        rref: &RulesetRef,
    ) -> Result<(Self, bool, bool), LoadError> {
        let value: serde_json::Value =
            serde_json::from_str(json).map_err(|e| LoadError::Json(e.to_string()))?;
        let legacy_equipment = value.get("worn").is_none();
        let legacy_object_timers = value.get("object_timers").is_none();
        let mut world: SimulationWorld =
            serde_json::from_str(json).map_err(|e| LoadError::Json(e.to_string()))?;
        if &world.ruleset_ref != rref {
            return Err(LoadError::RulesetMismatch {
                expected: Box::new(rref.clone()),
                found: Box::new(world.ruleset_ref),
            });
        }
        world.ruleset = rs;
        world.role_init(); // C: restore.c restgamestate
        world.restore_marks();
        world.adj_erinys();
        if !legacy_object_timers {
            world.validate_object_timers().map_err(LoadError::Json)?;
        }
        Ok((world, legacy_equipment, legacy_object_timers))
    }

    /// Normalize accepted native absence/tags and restore queue ordering once.
    /// This is not a user/registry migration or complete owner admission.
    pub(crate) fn prepare_native_import(
        json: &str,
        rs: Arc<Ruleset>,
        rref: &RulesetRef,
    ) -> Result<Self, LoadError> {
        Self::normalize_native_import(Self::decode_native_import(json, rs, rref)?)
    }

    /// The approved legacy transformation; callers must first use the native
    /// decoder and old-schema validators, without catchup or normalization.
    pub(crate) fn normalize_native_import(
        (mut world, legacy_equipment, legacy_object_timers): (Self, bool, bool),
    ) -> Result<Self, LoadError> {
        // Old saves lack these optional tags. Resolve through the owned
        // definition's canonical identity/profile, without guessing by name.
        let restore_tags = |item: &mut nethacked_arena::ItemRecord| {
            if let Some(def) = world.ruleset.item(&item.name) {
                if def.id == Some(ItemKindId::CORPSE) && item.corpse_species.is_none() {
                    item.corpse_species = Some(nethacked_arena::CorpseSpecies::Unspecified);
                }
                if def.id == Some(ItemKindId::ICE_BOX) {
                    item.is_ice_box = true;
                }
            }
        };
        for (_, item) in world.arena.items.iter_mut() {
            restore_tags(item);
        }
        for (_, stored) in &mut world.stored_levels {
            for (_, item) in &mut stored.items {
                restore_tags(item);
            }
        }
        world.register_existing_artifacts();
        // Before actual worn state existed, old saves represented the first
        // directly carried armor per slot as worn. Migrate only absent owners;
        // an explicit empty owner means the hero really is not wearing armor.
        if legacy_equipment {
            for id in world.invent() {
                let Some(item) = world.arena.items.get(id) else {
                    continue;
                };
                if item.class != ItemClass::Armor {
                    continue;
                }
                let slot = world
                    .ruleset
                    .item(&item.name)
                    .and_then(|def| def.armor.as_ref().map(|armor| armor.slot))
                    .or_else(|| nethacked_core::armor_slot(&item.name));
                if let Some(slot) = slot.filter(|s| world.worn_in(*s).is_none()) {
                    world.setworn(Some(id), crate::worn::armor_mask(slot));
                }
            }
        }
        world.reconcile_worn();
        world.recompute_hero_ac();
        if !legacy_object_timers {
            world.restore_saved_object_timers();
        } else {
            world
                .migrate_absent_corpse_timers()
                .map_err(|error| LoadError::Json(format!("legacy corpse timer: {error:?}")))?;
        }
        Ok(world)
    }

    /// Shared catchup, without broadening the public legacy load contract.
    fn catch_up_native_import(mut self) -> Self {
        // New absent-owner samples are already installed in source insertion order; saved-owner
        // restoration must not reverse their ties again. C restore.c:930 catches up after object
        // references are restored. No clock advance; off-level timers remain deferred.
        let expired = self.run_object_timers();
        if !expired.is_empty() {
            self.record_events(&expired);
        }
        // not modelled: `restore_waterlevel`, which moves each bubble by nothing: one at an edge
        // may turn and the Plane of Air draws; here the bubbles go on as they were saved (M8)
        self.vision_recalc_due();
        self
    }

    /// Register imported, cached and explicitly mutated records without RNG.
    pub fn register_existing_artifacts(&mut self) {
        let rules = &self.ruleset;
        let history = &mut self.arena.artiexist;
        let mut register = |item: &mut nethacked_arena::ItemRecord| {
            if item.artifact_id.is_none() {
                item.artifact_id = rules.artifact_id_for_item(&item.name).map(str::to_owned);
            }
            if let Some(id) = &item.artifact_id {
                history.insert(id.clone());
            }
        };
        for (_, item) in self.arena.items.iter_mut() {
            register(item);
        }
        for (_, stored) in &mut self.stored_levels {
            for (_, item) in &mut stored.items {
                register(item);
            }
        }
    }
}
