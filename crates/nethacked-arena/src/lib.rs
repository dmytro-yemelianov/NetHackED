//! Generational handle-based entity storage for NetHackED.
//!
//! Replaces NetHack's intrusive `union vptrs` and linked lists with type-safe generational handles.

use nethacked_types::{Alignment, Buc, Coord, Intrinsics, ItemClass, MonsterAbility};
use serde::{Deserialize, Serialize};

pub use nethacked_types::{ActorId, ItemDefinition, ItemId, LevelId};

mod mon_state;
pub use mon_state::{fmon_order, spawn_newest, Edog, MApType, MCoord, MSpeed, MonState};
mod obj_state;
pub use obj_state::{HowLost, ObjState};
mod slots;
pub use slots::Slots;

/// C's `BOULDER` object symbol, for the pile order.
const BOULDER: &str = "BOULDER";

/// C `otyp == BOULDER`.
fn is_boulder(item: &ItemRecord) -> bool {
    matches!(&item.definition, Some(ItemDefinition::Vanilla(symbol)) if symbol == BOULDER)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemLocation {
    Floor(Coord),
    InContainer(ItemId),
    CarriedBy(ActorId),
    Limbo,
}

/// Stable species identity, independent of table order and display names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CorpseSpecies {
    /// Explicit corpse factory without supplied species (no invented identity).
    Unspecified,
    /// Canonical C PM_* symbol, with its prefix omitted.
    Vanilla(String),
    /// Owned ruleset key for a pack-added species.
    Custom(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemRecord {
    /// Owned archetype identity; absence retains legacy exact-name lookup.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition: Option<ItemDefinition>,
    /// Detached supported monster state (C oextra->omonst), never a live actor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved_monster_traits: Option<Box<SavedMonsterTraits>>,
    /// Canonical C ART_* symbol; independent of display name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_id: Option<String>,
    pub name: String,
    pub class: ItemClass,
    pub weight: u32,
    pub buc: Buc,
    pub is_container: bool,
    pub is_bag_of_holding: bool,
    pub enchantment: i8,
    pub erosion: u8,
    pub proofed: bool,
    pub location: ItemLocation,
    /// The object's place in its chain (C's `nexthere` and `cobj` order, and
    /// the pack's `invent` chain): a higher number is newer, so nearer the
    /// head. Only [`EntityArena`] sets it. 0 is an old or hand-made record.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub link: u64,
    /// Species identity is distinct from the race used for cannibalism.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corpse_species: Option<CorpseSpecies>,
    /// Persisted C obj->norevive; independent of corpse age and species.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub corpse_no_revive: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_ice_box: bool,
    pub corpse_race: Option<String>,
    pub corpse_age: u32,
    pub rot_threshold: u32,
    /// Times recharged (C `obj->recharged`, read.c:729); distinct from `erosion`.
    #[serde(default)]
    pub recharged: u8,
    /// Stack size; weight stores the total stack weight (C obj->owt).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub quantity: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub poisoned: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub trapped: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub trap_known: bool,
    /// The rest of C's `struct obj` (knowledge bits, `o_id`, ...); see [`ObjState`].
    #[serde(default, skip_serializing_if = "ObjState::is_default")]
    pub obj: ObjState,
}

/// C pickup.c:64,2644–2663 freezes only an object directly in an ice box.
/// An enclosing ice box does not freeze a corpse inside an ordinary sack.
pub fn frozen_in_ice_box<'a>(
    item: &ItemRecord,
    lookup: impl Fn(ItemId) -> Option<&'a ItemRecord>,
) -> bool {
    match item.location {
        ItemLocation::InContainer(id) => lookup(id).is_some_and(|parent| parent.is_ice_box),
        _ => false,
    }
}

impl ItemRecord {
    /// Legacy records with a supplied race remain corpses even without payload.
    pub fn is_corpse(&self) -> bool {
        self.corpse_species.is_some() || self.corpse_race.is_some()
    }
}

fn one() -> u32 {
    1
}
fn is_one(value: &u32) -> bool {
    *value == 1
}
fn is_zero(value: &u64) -> bool {
    *value == 0
}

/// Persisted species key; display names may change independently.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActorSpecies {
    /// Canonical C PM_* symbol, without its prefix.
    Vanilla(String),
    /// Case-normalized exact owned definition name, without runtime decorations.
    Custom(String),
}

/// Actual persisted actor sex; absence records a legacy or unsupplied unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActorSex {
    Male,
    Female,
    Neuter,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sex: Option<ActorSex>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub species: Option<ActorSpecies>,
    pub name: String,
    pub coord: Coord,
    pub hp: u32,
    pub max_hp: u32,
    pub ac: i32,
    pub level: u32,
    pub speed: u32,
    /// C per-monster movement credit; constructors and legacy loads start at zero.
    #[serde(default)]
    pub movement: u32,
    pub alignment: Alignment,
    pub intrinsics: Intrinsics,
    pub is_player: bool,
    pub is_unique: bool,
    pub is_dead: bool,
    pub is_tame: bool,
    pub tameness: u32,
    pub abilities: Vec<MonsterAbility>,
    /// NetHack 5.0 C `mpeaceful` (`makemon.c:1299`). Monster does not attack or approach hero.
    #[serde(default)]
    pub is_peaceful: bool,
    /// C `mspec_used` (`monst.h`): turns until a special attack (breath) can
    /// be used again. Set by `breamm` (`mthrowu.c:1132`), decremented once per
    /// turn by `mon_regen` (`monmove.c:311`).
    #[serde(default)]
    pub mspec_used: u8,
    /// C `malign` (`makemon.c:2320-2366`). Precalculated alignment adjustment upon death.
    #[serde(default)]
    pub malign: i32,
    /// C `mflee`, including untimed flight after a successful theft.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_fleeing: bool,
    /// C `mcan`: monster cancellation is independent of hero armor MC.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_cancelled: bool,
    /// The rest of C's `struct monst`; see [`MonState`].
    #[serde(default, skip_serializing_if = "MonState::is_default")]
    pub mon: MonState,
}

/// Owned saved traits for a corpse or statue. ActorRecord contains no arena
/// handles: inventory, weapons and unsupported mextra are excluded. Per-actor
/// movement credit is copied, matching the C full-struct traits copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedMonsterTraits {
    pub actor: ActorRecord,
}

impl SavedMonsterTraits {
    /// Copy supported state without attaching it to an object or active arena.
    /// `base_level` must come from the actor's owned monster definition.
    /// C mkobj.c:2157–2193 keeps zero HP and clamps a drained maximum/current HP.
    pub fn from_actor(actor: &ActorRecord, base_level: u32) -> Self {
        let mut actor = actor.clone();
        // C MON_NOWEP (mkobj.c:2176) and MON_DETACH (mkobj.c:2192): no handle
        actor.mon.mw = None;
        if actor.max_hp <= base_level {
            actor.max_hp = base_level.saturating_add(1);
        }
        actor.hp = actor.hp.min(actor.max_hp);
        Self { actor }
    }
}

/// Native item allocation state: generational slots and their free list.
pub type ItemStorage = Slots<ItemId, ItemRecord>;
/// Native actor allocation state: generational slots and their free list.
pub type ActorStorage = Slots<ActorId, ActorRecord>;

/// The centralized entity arena replacing all ambient pointers.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(from = "ArenaWire")]
pub struct EntityArena {
    /// All artifacts ever created, including destroyed and cached objects.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub artifact_history: std::collections::BTreeSet<String>,
    pub items: ItemStorage,
    pub actors: ActorStorage,
    /// The last chain number given out (`ItemRecord::link`).
    #[serde(default)]
    pub next_link: u64,
}

/// What is read from a save: `next_link` is raised to the highest `link`.
#[derive(Deserialize)]
struct ArenaWire {
    #[serde(default)]
    artifact_history: std::collections::BTreeSet<String>,
    items: ItemStorage,
    actors: ActorStorage,
    #[serde(default)]
    next_link: u64,
}

impl From<ArenaWire> for EntityArena {
    fn from(wire: ArenaWire) -> Self {
        let highest = wire.items.iter().map(|(_, item)| item.link).max();
        Self {
            artifact_history: wire.artifact_history,
            items: wire.items,
            actors: wire.actors,
            next_link: wire.next_link.max(highest.unwrap_or(0)),
        }
    }
}

impl EntityArena {
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert an item into the arena.
    pub fn spawn_item(&mut self, item: ItemRecord) -> ItemId {
        self.register_artifact(&item);
        let id = self.items.insert(item);
        self.relink(id);
        id
    }

    /// Move an object to a new place and give it a new chain number: it goes
    /// to the head of its new chain (a floor pile, a container, the pack).
    /// On the floor C's `place_object` (mkobj.c) puts what is not a boulder
    /// under the boulders on top of the pile. An object that stays where it
    /// is keeps its number: do not call this for it.
    pub fn set_location(&mut self, id: ItemId, location: ItemLocation) {
        if let Some(item) = self.items.get_mut(id) {
            if matches!(item.location, ItemLocation::CarriedBy(_)) && item.location != location {
                item.obj.owornmask = 0; // it leaves the monster's pack
            }
            item.location = location;
            self.relink(id);
        }
    }

    fn relink(&mut self, id: ItemId) {
        relink(&mut self.items, &mut self.next_link, id);
    }

    pub fn register_artifact(&mut self, item: &ItemRecord) {
        if let Some(id) = &item.artifact_id {
            self.artifact_history.insert(id.clone());
        }
    }

    /// Insert an actor into the arena. It gets the next birth number: it is
    /// the newest, at the head of C's `fmon`.
    pub fn spawn_actor(&mut self, actor: ActorRecord) -> ActorId {
        spawn_newest(&mut self.actors, actor)
    }

    /// The actors in C's `fmon` order, newest birth first.
    pub fn fmon_order(&self) -> Vec<ActorId> {
        fmon_order(&self.actors)
    }

    /// Safely remove an item.
    pub fn destroy_item(&mut self, id: ItemId) -> Option<ItemRecord> {
        let item = self.items.remove(id)?;
        self.register_artifact(&item);
        Some(item)
    }

    /// Safely remove an actor.
    pub fn destroy_actor(&mut self, id: ActorId) -> Option<ActorRecord> {
        self.actors.remove(id)
    }

    /// The objects at one place, newest first: C's chain order. Equal numbers
    /// (old or hand-made records) keep the later slot first.
    fn chain(&self, place: &ItemLocation) -> Vec<ItemId> {
        chain(&self.items, place)
    }

    /// Query all items directly on the floor at a coordinate, top (newest)
    /// first, as C's `level.objects[x][y]` and `nexthere` run.
    pub fn items_at_floor(&self, coord: Coord) -> Vec<ItemId> {
        self.chain(&ItemLocation::Floor(coord))
    }

    /// Query all items carried by a specific actor.
    pub fn items_carried_by(&self, actor: ActorId) -> Vec<ItemId> {
        self.items
            .iter()
            .filter_map(|(id, item)| {
                if item.location == ItemLocation::CarriedBy(actor) {
                    Some(id)
                } else {
                    None
                }
            })
            .collect()
    }

    /// Query all items directly contained within a container, newest first,
    /// as C's `cobj` and `nobj` run.
    pub fn items_in_container(&self, container: ItemId) -> Vec<ItemId> {
        self.chain(&ItemLocation::InContainer(container))
    }

    /// Check if container contains item (directly or transitively) to prevent cycles.
    pub fn contains_transitive(&self, container: ItemId, target: ItemId) -> bool {
        let mut queue = vec![container];
        while let Some(current) = queue.pop() {
            if current == target {
                return true;
            }
            for child in self.items_in_container(current) {
                if child == target {
                    return true;
                }
                if self.items.get(child).is_some_and(|it| it.is_container) {
                    queue.push(child);
                }
            }
        }
        false
    }

    /// Advance represented elapsed corpse age, once per world turn. Ice boxes
    /// preserve the current age; removal resumes from that preserved value.
    pub fn advance_corpse_ages(&mut self) {
        let advancing: Vec<_> = self
            .items
            .iter()
            .filter_map(|(id, item)| {
                (item.is_corpse() && !frozen_in_ice_box(item, |parent| self.items.get(parent)))
                    .then_some(id)
            })
            .collect();
        for id in advancing {
            if let Some(item) = self.items.get_mut(id) {
                item.corpse_age = item.corpse_age.saturating_add(1);
            }
        }
    }

    /// Calculate the recursive weight of an item or container in the arena.
    pub fn calculate_total_weight(&self, id: ItemId) -> u32 {
        calculate_total_weight(&self.items, id)
    }
}

/// The objects at one place, newest first; equal numbers (old or hand-made
/// records) keep the later slot first.
pub fn chain(items: &ItemStorage, place: &ItemLocation) -> Vec<ItemId> {
    let mut ids: Vec<ItemId> = items
        .iter()
        .filter_map(|(id, item)| (item.location == *place).then_some(id))
        .collect();
    ids.reverse();
    ids.sort_by_key(|id| std::cmp::Reverse(items[*id].link));
    ids
}

/// Give `id`, which has just come to its location, the next chain number.
/// On the floor C's `place_object` (mkobj.c) puts what is not a boulder
/// under the boulders on top of the pile: those get numbers after it.
// C: mkobj.c place_object
pub fn relink(items: &mut ItemStorage, next_link: &mut u64, id: ItemId) {
    *next_link += 1;
    let Some(item) = items.get_mut(id) else {
        return;
    };
    item.link = *next_link;
    let ItemLocation::Floor(at) = item.location else {
        return;
    };
    if is_boulder(item) {
        return;
    }
    let mut pile = chain(items, &ItemLocation::Floor(at));
    pile.retain(|other| *other != id);
    let boulders = pile.into_iter().take_while(|o| is_boulder(&items[*o]));
    // lowest boulder first, so that their order stays
    for boulder in boulders.collect::<Vec<_>>().into_iter().rev() {
        *next_link += 1;
        items[boulder].link = *next_link;
    }
}

/// The same recursive weight law for an owned ItemStorage without an arena.
pub fn calculate_total_weight(items: &ItemStorage, id: ItemId) -> u32 {
    let Some(item) = items.get(id) else {
        return 0;
    };

    if !item.is_container {
        return item.weight;
    }

    let inner_weight: u32 = items
        .iter()
        .filter_map(|(child, record)| {
            (record.location == ItemLocation::InContainer(id)).then_some(child)
        })
        .fold(0u32, |weight, child| {
            weight.saturating_add(calculate_total_weight(items, child))
        });

    let effective_inner = if item.is_bag_of_holding {
        // NetHack 5.0 rounding up: (cwt + 1) / 2 for uncursed default
        match item.buc {
            Buc::Blessed => inner_weight.div_ceil(4),
            Buc::Uncursed => inner_weight.div_ceil(2),
            Buc::Cursed => inner_weight.saturating_mul(2),
        }
    } else {
        inner_weight
    };

    item.weight.saturating_add(effective_inner)
}

/// C `inv_rank(o)` (invent.c:739): the letter's code with bit 040 flipped, so
/// that `$` comes first and lowercase before uppercase.
pub fn inv_rank(invlet: char) -> u8 {
    (invlet as u32 as u8) ^ 0o40
}

/// Sort `ids` into C's inventory order (`reorder_invent`, invent.c:742): a
/// stable sort by [`inv_rank`]. Every object C carries has a letter; a record
/// a test or a tool puts in a pack by hand has none (`'\0'`) and goes last, so
/// that it stays behind the kit, as in the order given.
/// Equal letters (the overflow `#`) go newest first: `addinv_core0` puts a
/// new object at the head and `reorder_invent` keeps equal letters in order.
pub fn sort_invent(items: &ItemStorage, ids: &mut [ItemId]) {
    ids.sort_by_key(|id| {
        let item = items.get(*id);
        let invlet = item.map_or('\0', |item| item.obj.invlet);
        let link = item.map_or(0, |item| item.link);
        let newest = if invlet == '\0' { 0 } else { u64::MAX - link };
        (invlet == '\0', inv_rank(invlet), newest)
    });
}

/// Sum every directly carried root using the recursive item weight law.
pub fn carried_weight(items: &ItemStorage, actor: ActorId) -> u32 {
    items
        .iter()
        .filter_map(|(id, item)| (item.location == ItemLocation::CarriedBy(actor)).then_some(id))
        .fold(0u32, |sum, id| {
            sum.saturating_add(calculate_total_weight(items, id))
        })
}

#[cfg(test)]
mod pile_tests;
#[cfg(test)]
mod tests;
