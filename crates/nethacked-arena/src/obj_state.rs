//! The per-object state of C's `struct obj` that the identification code
//! reads and writes (obj.h): the knowledge bits, both erosion kinds, grease,
//! the id, the age and the object's own name.

use nethacked_types::Coord;
use serde::{Deserialize, Serialize};

use crate::CorpseSpecies;

/// C's `how_lost` (obj.h:481): how an object left the hero's pack.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HowLost {
    /// `LOST_NONE`: still in the pack, or a way not covered below.
    #[default]
    None,
    /// `LOST_THROWN`: thrown or fired by the hero.
    Thrown,
    /// `LOST_DROPPED`: dropped or tipped out of a container by the hero.
    Dropped,
    /// `LOST_STOLEN`: stolen from the hero by a monster.
    Stolen,
    /// `LOST_EXPLODING`: the object is exploding (a potion of oil).
    Exploding,
}

/// What C keeps in `struct obj` besides the fields [`crate::ItemRecord`]
/// already models. The default is the *staged* state: every knowledge bit set,
/// as for an object a test or the first level builds directly. Only `mksobj`
/// makes an object as C does (`unknow_object`, M4 wave 1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ObjState {
    /// C `o_id`: the object's number, from `next_ident` (0: none yet).
    pub o_id: u32,
    /// C `known`: the enchantment or charges are known.
    pub known: bool,
    /// C `dknown`: the hero has seen the description.
    pub dknown: bool,
    /// C `bknown`: the blessed or cursed state is known.
    pub bknown: bool,
    /// C `rknown`: the erodeproofing is known.
    pub rknown: bool,
    /// C `cknown`: the contents of a container are known.
    pub cknown: bool,
    /// C `lknown`: the lock state is known.
    pub lknown: bool,
    /// C `oeroded2`: the second erosion kind (corrosion or rot), 0 to 3. The
    /// record's `erosion` is C's `oeroded` (burn or rust).
    pub oeroded2: u8,
    /// C `greased`.
    pub greased: bool,
    /// C `nomerge`: the object must not merge (set while it is being split).
    pub nomerge: bool,
    /// C `age`: the turn the object was made, or its fuel.
    pub age: i64,
    /// C `oeaten`: the nutrition left of a partly eaten food.
    pub oeaten: u32,
    /// C `spestudied` (obj.h:169, `usecount` of a spellbook): the times it
    /// has been studied.
    pub spestudied: u32,
    /// C `bypass` (obj.h:144): `bhito` skips it.
    pub bypass: bool,
    /// C `odiluted`: a diluted potion.
    pub odiluted: bool,
    /// C `obroken`: a broken lock or box.
    pub obroken: bool,
    /// C `lamplit` (obj.h:104): a lit lamp, lantern or candle. A new light is
    /// dark (mkobj.c:989-1009); the engine used to read `enchantment > 0`.
    pub lamplit: bool,
    /// C `invlet`: the inventory letter, `'\0'` while the object has none.
    pub invlet: char,
    /// C `how_lost` (obj.h:147): how the object left the pack last.
    pub how_lost: HowLost,
    /// C `pickup_prev` (obj.h:145): the hero picked it up before.
    pub pickup_prev: bool,
    /// C `wishedfor` (obj.h:170, `usecount`): the object came from a wish,
    /// for `hold_another_object`.
    pub wishedfor: bool,
    /// C `in_use` (obj.h:131): it is being used up, for the messages before
    /// it goes.
    pub in_use: bool,
    /// C `ONAME`: the name the hero gave this object.
    pub oname: Option<String>,
    /// C `corpsenm` of an egg, tin, statue or figurine. A corpse keeps the
    /// record's `corpse_species`, and `ItemRecord::is_corpse()` does not read
    /// this field, so no reader of corpses sees an egg.
    pub corpsenm: Option<CorpseSpecies>,
    /// C `owornmask` of an object a monster wears or wields: the bits of
    /// `WornMask` (a `u32`, because this crate does not depend on
    /// `nethacked-data`). The hero's objects keep theirs in `worn`. The object
    /// loses it when it leaves the monster's pack.
    #[serde(skip_serializing_if = "is_zero")]
    pub owornmask: u32,
    /// C `leashmon` (obj.h, which C keeps in `corpsenm`): the `m_id` of the pet a leash
    /// is tied to, or of the monster a saddle is on; 0 for none.
    #[serde(skip_serializing_if = "is_zero")]
    pub leashmon: u32,
    /// C `ox`: the column of the square it lay on last, 0 while it never lay on one. Not its
    /// place, which is the record's `location`: a carried object keeps it.
    #[serde(skip_serializing_if = "is_origin")]
    pub ox: u8,
    /// C `oy`: the row of that square.
    #[serde(skip_serializing_if = "is_origin")]
    pub oy: u8,
    /// C `unpaid` (obj.h:93): the hero holds it and it is on a shopkeeper's bill.
    pub unpaid: bool,
    /// C `no_charge` (obj.h:98): the shopkeeper does not charge for it.
    pub no_charge: bool,
    /// C `OMID` (oextra `omid`): the `m_id` of the monster a corpse or statue was.
    pub omid: Option<u32>,
    /// C `OMONST` (oextra `omonst`): the monster a corpse, statue or figurine saved.
    pub omonst: Option<Box<crate::ActorRecord>>,
    /// C `OMAILCMD` (oextra `omailcmd`): the command a scroll of mail runs.
    pub omailcmd: Option<String>,
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}

fn is_origin(value: &u8) -> bool {
    *value == 0
}

impl ObjState {
    // C: do_name.c new_oname
    pub fn new_oname(&mut self, name: &str) {
        self.oname = Some(name.to_string());
    }

    // C: do_name.c free_oname
    pub fn free_oname(&mut self) {
        self.oname = None;
    }

    /// `c` is the square it lay on last (`ox`, `oy`).
    // C: mkobj.c place_object
    pub fn lay_at(&mut self, c: Coord) {
        (self.ox, self.oy) = (c.x as u8, c.y as u8);
    }

    // C: mkobj.c free_omid
    pub fn free_omid(&mut self) {
        self.omid = None;
    }

    /// Whether this is the staged state (the wire omits it).
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

impl Default for ObjState {
    fn default() -> Self {
        Self {
            o_id: 0,
            known: true,
            dknown: true,
            bknown: true,
            rknown: true,
            cknown: true,
            lknown: true,
            oeroded2: 0,
            greased: false,
            nomerge: false,
            age: 0,
            leashmon: 0,
            oeaten: 0,
            spestudied: 0,
            bypass: false,
            odiluted: false,
            obroken: false,
            lamplit: false,
            invlet: '\0',
            how_lost: HowLost::None,
            pickup_prev: false,
            wishedfor: false,
            in_use: false,
            oname: None,
            corpsenm: None,
            owornmask: 0,
            ox: 0,
            oy: 0,
            unpaid: false,
            no_charge: false,
            omid: None,
            omonst: None,
            omailcmd: None,
        }
    }
}
