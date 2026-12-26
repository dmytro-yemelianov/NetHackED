//! Graveyard bones level persistence and ghost reincarnation.

use nethacked_arena::{HowLost, ItemId, ItemLocation, ItemRecord};
use nethacked_core::{corrupt_buc_on_death, is_valid_bones_level};
use nethacked_i18n::Messages;
use nethacked_types::ONAME_BONES;
use nethacked_types::{BonesData, BonesItem};

use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

/// Items that `resetobjs` always curses in bones (C `bones.c:170-189`): the Amulet of
/// Yendor (fake Amulet, `:173`) and the invocation items (Candelabrum `:183`, Bell `:186`,
/// Book of the Dead `:189`). Quest artifacts are NOT in this list: they take the normal
/// `rn2(5)` curse roll (`bones.c:291`). Bones records do not carry the item kind, so
/// detection is by name.
pub fn always_cursed_in_bones(name: &str) -> bool {
    const ALWAYS: [&str; 4] = [
        "Amulet of Yendor",
        "Candelabrum of Invocation",
        "Bell of Opening",
        "Book of the Dead",
    ];
    ALWAYS.iter().any(|q| q.eq_ignore_ascii_case(name))
}

impl SimulationWorld {
    /// An object of a bones level as it is read back (C `savebones`, bones.c
    /// :104, saves it; `getlev`, restore.c:255, numbers it): what the old hero
    /// knew of it is gone, and it takes a new number.
    fn restore_bones_object(&mut self, id: ItemId) {
        self.artifact_origin(id, ONAME_BONES, &mut Vec::new());
        let uses_known = self.uses_known(id);
        let o_id = self.next_ident();
        let item = &mut self.arena.items[id];
        item.trap_known = false;
        let obj = &mut item.obj;
        obj.known = !uses_known;
        (obj.dknown, obj.bknown, obj.rknown) = (false, false, false);
        (obj.lknown, obj.cknown) = (false, false);
        obj.invlet = '\0';
        obj.how_lost = HowLost::None;
        obj.o_id = o_id;
    }

    /// Saves dead adventurer state and corrupted gear to the bones graveyard file.
    pub fn save_bones(&mut self, killer: &str) -> Option<BonesData> {
        self.register_existing_artifacts();
        if !is_valid_bones_level(self.depth as u32) {
            return None;
        }

        let player = self.arena.actors.get(self.player_id).cloned()?;
        let carried_ids = self.invent();

        let mut bones_items = Vec::new();
        for id in carried_ids {
            let roll = self.rn2(5);
            if let Some(item) = self.arena.items.get(id) {
                bones_items.push(BonesItem {
                    definition: item.definition.clone(),
                    artifact_id: item.artifact_id.clone(),
                    name: item.name.clone(),
                    class: item.class,
                    weight: item.weight,
                    buc: corrupt_buc_on_death(item.buc, always_cursed_in_bones(&item.name), roll),
                    enchantment: item.enchantment,
                });
            }
        }

        let bones = BonesData {
            depth: self.depth as u32,
            hero_name: player.name.clone(),
            hero_level: player.level,
            max_hp: player.max_hp,
            ac: player.ac,
            death_coord: player.coord,
            items: bones_items,
            killer: killer.to_string(),
        };

        self.bones_storage.push(bones.clone());
        Some(bones)
    }

    /// The ghost of a bones file, asleep where its hero died. C makes it while
    /// it saves the bones level; the engine, when the next hero comes.
    // not modelled: the sex of the dead hero, `mextra->ebones`, and what C
    // does first, `clear_bypasses` and `unpunish` (M8)
    // not modelled: `unleash_all`, `dismount_steed` for bones (M8)
    // C: bones.c savebones
    fn make_bones_ghost(&mut self, bones: &BonesData, events: &mut Vec<GameEvent>) {
        let Some(species) = self.species_named("ghost") else {
            return;
        };
        // C: "trick makemon() into allowing monster creation on your location"
        let in_mklev = std::mem::replace(&mut self.in_mklev, true);
        let flags = MmFlags::NONAME | MmFlags::ADJACENTOK;
        let ghost = self.makemon(Some(species), Some(bones.death_coord), flags, events);
        self.in_mklev = in_mklev;
        let Some(ghost) = ghost else {
            return;
        };
        self.christen_monst(ghost, &bones.hero_name);
        let ghost = &mut self.arena.actors[ghost];
        ghost.name = format!("ghost of {}", bones.hero_name);
        ghost.level = bones.hero_level.max(1);
        ghost.max_hp = nethacked_core::create_ghost_hp(bones.max_hp);
        ghost.hp = ghost.max_hp;
        ghost.mon.msleeping = true;
    }

    /// Checks if a graveyard bones file exists for the current depth and spawns the ghost and corrupted items.
    pub fn check_and_load_bones(&mut self) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let depth_val = self.depth as u32;

        if let Some(idx) = self.bones_storage.iter().position(|b| b.depth == depth_val) {
            let bones = self.bones_storage.remove(idx);

            // 1. Spawn the vengeful ghost at the death site
            self.make_bones_ghost(&bones, &mut events);

            // 2. Scatter corrupted (cursed) equipment across neighboring floor tiles
            let mut scatter_coords = bones.death_coord.neighbors();
            scatter_coords.insert(0, bones.death_coord);

            for (i, b_item) in bones.items.into_iter().enumerate() {
                let target_coord = scatter_coords[i % scatter_coords.len()];
                if self.level.is_passable(target_coord) {
                    let id = self.arena.spawn_item(ItemRecord {
                        link: 0,
                        definition: b_item.definition,
                        saved_monster_traits: None,
                        artifact_id: b_item.artifact_id.or_else(|| {
                            self.ruleset
                                .artifact_id_for_item(&b_item.name)
                                .map(str::to_owned)
                        }),
                        name: b_item.name,
                        class: b_item.class,
                        weight: b_item.weight,
                        buc: b_item.buc,
                        is_container: false,
                        is_bag_of_holding: false,
                        enchantment: b_item.enchantment,
                        erosion: 0,
                        proofed: false,
                        location: ItemLocation::Floor(target_coord),
                        corpse_no_revive: false,
                        corpse_species: None,
                        is_ice_box: false,
                        corpse_race: None,
                        corpse_age: 0,
                        rot_threshold: 50,
                        recharged: 0,
                        quantity: 1,
                        poisoned: false,
                        locked: false,
                        trapped: false,
                        trap_known: false,
                        obj: Default::default(),
                    });
                    self.restore_bones_object(id);
                }
            }

            events.push(GameEvent::LogMessage {
                text: Messages::ghost_encounter(&bones.hero_name, self.locale),
            });
        }

        events
    }
}
