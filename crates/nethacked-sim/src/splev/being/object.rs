//! `create_object`: an object of a level file as C's `object` describes it.

use nethacked_arena::ItemId;
use nethacked_data::{ItemClass, ItemKindId as K};
use nethacked_lua::Error;
use nethacked_types::Coord;

use super::monster::DRY;
use super::object_name::def_char_to_objclass;
use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::splev::lua::location::square;
use crate::splev::MAX_CONTAINMENT;
use crate::world::SimulationWorld;

/// C's `spe` for an enchantment by chance.
pub(super) const SPE_RANDOM: i32 = -127;

/// C `object` (sp_lev.h). The numbers that are C's booleans are its `int`s: -1 is by chance.
#[derive(Debug, Clone)]
pub(super) struct Object {
    pub name: Option<String>,
    pub corpsenm: Option<Mndx>,
    pub id: Option<K>,
    pub spe: i32,
    pub coord: i64,
    /// C `class`: `None` is -1.
    pub class: Option<char>,
    pub curse_state: usize,
    pub quan: i32,
    pub eroded: i32,
    pub locked: i32,
    pub trapped: i32,
    pub tknown: i32,
    pub recharged: i32,
    pub buried: bool,
    pub lit: bool,
    pub greased: bool,
    pub broken: bool,
    pub achievement: bool,
    /// C `SP_OBJ_CONTENT` of `containment`.
    pub content: bool,
    /// C `SP_OBJ_CONTAINER` of `containment`.
    pub container: bool,
}

impl Default for Object {
    // C: part of lspo_object (sp_lev.c)
    fn default() -> Self {
        Self {
            name: None,
            corpsenm: None,
            id: None,
            spe: SPE_RANDOM,
            coord: 0,
            class: None,
            curse_state: 0,
            quan: -1,
            eroded: 0,
            locked: -1,
            trapped: -1,
            tknown: -1,
            recharged: 0,
            buried: false,
            lit: false,
            greased: false,
            broken: false,
            achievement: false,
            content: false,
            container: false,
        }
    }
}

/// What became of the object in the box or the pack it is meant for.
enum Held {
    /// It is there, on the floor, or in this stack.
    At(ItemId),
    /// Its box is gone, and it with it.
    Gone,
}

impl SimulationWorld {
    /// The object `o` of a level file, in the room `croom` or on the map, in the box or the
    /// pack of a monster if the file fills one; `None` when it is gone again. An unknown class
    /// is an error of the file; C stops the game.
    // not modelled: the `simpleonames` of impossible()'s unknown achievement (interface, M8)
    // C: sp_lev.c create_object
    pub(super) fn create_object(
        &mut self,
        o: &Object,
        croom: Option<usize>,
        events: &mut Vec<GameEvent>,
    ) -> Result<Option<ItemId>, Error> {
        let (x, y) = self.get_location_coord(DRY, croom, o.coord);
        let Some(at) = square(x, y) else {
            return Ok(None);
        };
        let otmp = self.object_of_file(o, at)?;
        self.object_nature(otmp, o);
        self.object_state(otmp, o);

        let otmp = match self.object_holder(otmp, o, events) {
            Held::At(otmp) => otmp,
            Held::Gone => return Ok(None),
        };
        if o.container {
            self.delete_contents(otmp);
            self.push_container(otmp);
        }
        if o.id == Some(K::STATUE) && o.corpsenm.is_none() && self.on_medusa_level() {
            self.petrified_monster(otmp, events);
        }
        if o.achievement {
            self.achievement_prize(otmp);
        }
        if o.content {
            return Ok(Some(otmp));
        }
        self.stack_where_made(otmp, at, events);
        if o.lit {
            self.light_object(otmp);
        }
        if o.buried && self.bury_an_obj(otmp, &mut Vec::new()).1 {
            let making = self.making_mut();
            if let Some(inner) = making.container_idx.checked_sub(1) {
                making.container_obj[inner] = None;
            }
            return Ok(None);
        }
        Ok(Some(otmp))
    }

    /// The new object, on the floor at `at`.
    // C: part of create_object (sp_lev.c)
    fn object_of_file(&mut self, o: &Object, at: Coord) -> Result<ItemId, Error> {
        let artif = o.name.is_none();
        Ok(match (o.class, o.id) {
            (None, _) => self.mkobj_at(None, at, artif),
            (Some(_), Some(id)) => self.mksobj_at(id, at, true, artif),
            (Some(c), None) => match def_char_to_objclass(c) {
                Some(ItemClass::Coin) => self.mkgold(0, at),
                Some(oclass) => self.mkobj_at(Some(oclass), at, artif),
                None => {
                    let text = format!("create_object:  unexpected object class '{c}'");
                    return Err(Error::msg(text));
                }
            },
        })
    }

    /// The enchantment, the blessing, the species and the name.
    // C: part of create_object (sp_lev.c)
    fn object_nature(&mut self, otmp: ItemId, o: &Object) {
        if o.spe != SPE_RANDOM {
            self.arena.items[otmp].enchantment = o.spe as i8;
        }
        match o.curse_state {
            1 => self.bless(otmp),
            2 => {
                self.unbless(otmp);
                self.uncurse(otmp);
            }
            3 => self.curse(otmp),
            4 => self.uncurse(otmp),
            5 => self.blessorcurse(otmp, 1),
            6 => self.unbless(otmp),
            _ => {} // keep what mkobj gave
        }
        // C's -2, a species by chance, is in no reader of the file. The timers of an egg and a
        // corpse are set_corpsenm's.
        if o.corpsenm.is_some() {
            let place = self.birthplace();
            self.set_corpsenm(otmp, o.corpsenm, place);
        }
        if let Some(name) = &o.name {
            self.oname_as(
                otmp,
                name,
                nethacked_types::ONAME_LEVEL_DEF,
                &mut Vec::new(),
            );
            // not modelled: novelidx, which of the novels a novel is (M8)
        }
    }

    /// Erosion, charges, lock, trap, grease and number.
    // C: part of create_object (sp_lev.c)
    fn object_state(&mut self, otmp: ItemId, o: &Object) {
        let item = &mut self.arena.items[otmp];
        if o.eroded < 0 {
            item.proofed = true;
        } else {
            item.erosion = (o.eroded % 4) as u8;
            item.obj.oeroded2 = ((o.eroded >> 2) % 4) as u8;
            // only a file that says nothing of erosion takes the proof away
            item.proofed &= o.eroded != 0;
        }
        if o.recharged != 0 {
            item.recharged = (o.recharged % 8) as u8;
        }
        if matches!(o.locked, 0 | 1) {
            item.locked = o.locked == 1;
        } else if o.broken {
            (item.obj.obroken, item.locked) = (true, false);
        }
        if matches!(o.trapped, 0 | 1) {
            item.trapped = o.trapped == 1;
        }
        if o.trapped != 0 && matches!(o.tknown, 0 | 1) {
            item.trap_known = o.tknown == 1;
        }
        item.obj.greased = o.greased;
        if o.quan > 0 && self.merges(otmp) {
            self.arena.items[otmp].quantity = o.quan as u32;
            self.set_own_weight(otmp);
        }
    }

    /// C `objects[otmp->otyp].oc_merge`.
    pub(super) fn merges(&self, otmp: ItemId) -> bool {
        crate::mkobj::kinds::oc_merge(self.arena.items[otmp].class, self.otyp(otmp))
    }

    /// Puts the object into the box or the pack the file fills.
    // C: part of create_object (sp_lev.c)
    fn object_holder(&mut self, otmp: ItemId, o: &Object, events: &mut Vec<GameEvent>) -> Held {
        let making = self.making_mut();
        let carrier = making.invent_carrying_monster;
        let inner = making.container_idx.checked_sub(1);
        let Some(inner) = inner.filter(|_| o.content || carrier.is_some()) else {
            // without a carrier its monster may be gone for a good reason, a unique demon
            // that was made before: the object stays on the floor
            if let Some(carrier) = carrier {
                return self.object_to_monster(otmp, carrier, events);
            }
            return Held::At(otmp);
        };
        let Some(cobj) = making.container_obj[inner] else {
            self.obj_extract_self(otmp);
            // C: artifact_exists(otmp, name, FALSE): the artifact can be made again
            if let Some(artifact) = self.arena.items[otmp].artifact_id.take() {
                self.arena.artiexist.remove(&artifact);
            }
            self.obfree(otmp);
            return Held::Gone;
        };
        self.obj_extract_self(otmp);
        let otmp = self.add_to_container(cobj, otmp);
        self.set_own_weight(cobj);
        Held::At(otmp)
    }

    // C: part of create_object (sp_lev.c)
    fn object_to_monster(
        &mut self,
        otmp: ItemId,
        carrier: nethacked_arena::ActorId,
        events: &mut Vec<GameEvent>,
    ) -> Held {
        self.obj_extract_self(otmp);
        if self.otyp(otmp) == Some(K::SADDLE) && self.can_saddle(carrier) {
            self.put_saddle_on_mon(Some(otmp), carrier, events);
        } else if self.mpickobj(carrier, otmp, events) {
            return Held::Gone; // C goes on with the freed object
        }
        Held::At(otmp)
    }

    // C: part of create_object (sp_lev.c)
    fn push_container(&mut self, otmp: ItemId) {
        let making = self.making_mut();
        // not modelled: impossible("create_object: too deeply nested containers.")
        // (interface, M8)
        if making.container_idx < MAX_CONTAINMENT {
            making.container_obj[making.container_idx] = Some(otmp);
            making.container_idx += 1;
        }
    }

    /// C `stackobj(otmp)`, which looks at the square the object was made on also when a
    /// monster has it by now: it takes in what lies there and merges.
    // C: invent.c stackobj
    fn stack_where_made(&mut self, otmp: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        for lying in self.arena.items_at_floor(at) {
            if lying != otmp && self.merged(otmp, lying, events) {
                break;
            }
        }
    }

    /// `begin_burn(otmp, FALSE)` of C: a lamp without oil stays dark.
    // C: part of `begin_burn` (timeout.c)
    fn light_object(&mut self, otmp: ItemId) {
        if self.artifact_light(otmp) {
            return self.begin_artifact_light(otmp);
        }
        let magic = self.otyp(otmp) == Some(K::MAGIC_LAMP);
        let burns = matches!(
            self.otyp(otmp),
            Some(
                K::POT_OIL
                    | K::BRASS_LANTERN
                    | K::OIL_LAMP
                    | K::CANDELABRUM_OF_INVOCATION
                    | K::WAX_CANDLE
                    | K::TALLOW_CANDLE
            )
        );
        if magic || (burns && self.arena.items[otmp].obj.age != 0) {
            // not modelled: the timer BURN_OBJECT, the age it takes and new_light_source (M7)
            self.arena.items[otmp].obj.lamplit = true;
        }
    }
}
