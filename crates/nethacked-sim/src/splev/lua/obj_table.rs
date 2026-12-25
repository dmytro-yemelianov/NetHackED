//! C `nhlobj.c`: an object, and its type, as a table (`o:totable()`, `o:class()`).

use nethacked_arena::{ItemId, ItemLocation, ItemRecord};
use nethacked_data::items::item_skill_id;
use nethacked_data::monsters::{pmname, MonGender};
use nethacked_data::{objclass_of, ItemClass, ItemKindId as K, ObjIdx};
use nethacked_lua::{Error, Value};
use nethacked_types::{Buc, CORPSTAT_FEMALE, CORPSTAT_HISTORIC, CORPSTAT_MALE};

use super::args::{nhl_add_table_entry_char, nhl_add_table_entry_int};
use super::args::{nhl_add_table_entry_str, nhl_error};
use super::des::HostFns;
use super::obj::l_obj_check;
use super::State;
use crate::identify::is_container;
use crate::world::SimulationWorld;

type Ret = Result<Vec<Value>, Error>;

pub(super) const METHODS: HostFns = &[
    ("totable", l_obj_to_table),
    ("class", l_obj_objects_to_table),
];

/// Sets the numbers of a table.
fn set_ints(lua: &mut State, table: &Value, fields: &[(&str, i64)]) {
    for &(name, value) in fields {
        nhl_add_table_entry_int(lua, table, name, value);
    }
}

/// A string where C adds the field only when there is one.
fn set_some(lua: &mut State, table: &Value, name: &str, value: Option<&str>) {
    if value.is_some() {
        nhl_add_table_entry_str(lua, table, name, value);
    }
}

/// `obj.class(o)`, `o:class()` or `obj.class(otbl.otyp)`: the type of an object.
// C: nhlobj.c l_obj_objects_to_table
fn l_obj_objects_to_table(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let kind = match args.as_slice() {
        [v @ (Value::Int(_) | Value::Float(_))] => {
            // not modelled: the strange object and the generic objects, 0 to 17 (M8)
            let otyp = u16::try_from(lua.check_int(Some(v), 1)?).ok();
            otyp.and_then(ObjIdx::from_c_otyp).and_then(ObjIdx::kind)
        }
        [Value::Userdata(_)] => {
            let obj = l_obj_check(lua, &args, 1)?;
            obj.and_then(|obj| world.otyp(obj))
        }
        _ => None,
    };
    let Some(kind) = kind else {
        let msg = "l_obj_objects_to_table: Wrong args";
        return Err(nhl_error(lua, msg));
    };
    let table = lua.new_table();
    class_table(lua, world, &table, kind);
    Ok(vec![table])
}

/// The fields of C `struct objclass`.
// not modelled: big, which no level file reads (M8)
// C: nhlobj.c l_obj_objects_to_table
fn class_table(lua: &mut State, world: &SimulationWorld, table: &Value, kind: K) {
    let Some(def) = world.ruleset.item_by_id(kind) else {
        return;
    };
    let o = objclass_of(kind);
    set_some(lua, table, "name", Some(&def.name));
    set_some(lua, table, "descr", world.oc_descr(kind));
    set_some(lua, table, "uname", world.oc_uname(kind));
    set_ints(
        lua,
        table,
        &[
            ("name_known", world.oc_name_known(kind).into()),
            ("merge", o.merge.into()),
            ("uses_known", o.uses_known.into()),
            ("encountered", world.oc_encountered(kind).into()),
            ("magic", o.magic.into()),
            ("charged", o.charged.into()),
            ("unique", o.unique.into()),
            ("nowish", o.nowish.into()),
            ("tough", world.oc_tough(kind).into()),
            ("dir", o.dir.into()),
        ],
    );
    let material = world.oc_material(kind).name();
    nhl_add_table_entry_str(lua, table, "material", Some(material));
    let oprop = def.oprop.map_or(0, |prop| prop as i64);
    nhl_add_table_entry_int(lua, table, "oprop", oprop);
    nhl_add_table_entry_char(lua, table, "class", def.class.symbol());
    set_ints(
        lua,
        table,
        &[
            ("delay", def.oc_delay.into()),
            ("color", world.oc_color(kind).into()),
            ("prob", world.oc_prob(kind).into()),
            ("weight", def.weight.into()),
            ("cost", def.cost.into()),
            ("damage_small", def.damage_small.1.into()),
            ("damage_large", def.damage_large.1.into()),
            ("nutrition", def.nutrition.into()),
        ],
    );
}

/// `o:totable()`: the fields of an object; `NO_OBJ` is 1 when there is none.
// C: nhlobj.c l_obj_to_table
fn l_obj_to_table(lua: &mut State, world: &mut SimulationWorld, args: Vec<Value>) -> Ret {
    let obj = l_obj_check(lua, &args, 1)?;
    let table = lua.new_table();
    let Some(obj) = world.lobj_is_ok(obj) else {
        nhl_add_table_entry_int(lua, &table, "NO_OBJ", 1);
        return Ok(vec![table]);
    };
    let item = &world.arena.items[obj];
    let kind = world.otyp(obj);
    type_fields(lua, world, &table, obj);
    if let Some(kind @ (K::CORPSE | K::STATUE)) = kind {
        let spe = i64::from(item.enchantment);
        let bit = |bit: i64| i64::from(spe & bit != 0);
        if kind == K::STATUE {
            set_ints(lua, &table, &[("historic", bit(CORPSTAT_HISTORIC.into()))]);
        }
        let sex = [
            ("male", bit(CORPSTAT_MALE.into())),
            ("female", bit(CORPSTAT_FEMALE.into())),
        ];
        set_ints(lua, &table, &sex);
    }
    nhl_add_table_entry_char(lua, &table, "oclass", item.class.symbol());
    nhl_add_table_entry_char(lua, &table, "invlet", item.obj.invlet);
    state_fields(lua, world, &table, obj);
    species_fields(lua, world, &table, obj);
    set_ints(
        lua,
        &table,
        &[
            ("oeaten", item.obj.oeaten.into()),
            ("age", item.obj.age),
            ("owornmask", world.owornmask(obj).0.into()),
            ("has_oname", item.obj.oname.is_some().into()),
        ],
    );
    set_some(lua, &table, "oname", item.obj.oname.as_deref());
    Ok(vec![table])
}

/// What it is, where and how much.
// C: nhlobj.c l_obj_to_table
fn type_fields(lua: &mut State, world: &SimulationWorld, table: &Value, obj: ItemId) {
    let item = &world.arena.items[obj];
    let kind = world.otyp(obj);
    let (ox, oy) = match item.location {
        ItemLocation::Floor(at) | ItemLocation::Buried(at) => (at.x as i64, at.y as i64),
        _ => (0, 0),
    };
    let otyp = kind.map_or(0, |kind| kind.obj_index().c_otyp().into());
    let head = [
        ("has_contents", world.has_contents(obj).into()),
        ("is_container", kind.is_some_and(is_container).into()),
        ("o_id", item.obj.o_id.into()),
        ("ox", ox),
        ("oy", oy),
        ("otyp", otyp),
    ];
    set_ints(lua, table, &head);
    if let Some(kind) = kind {
        let def = world.ruleset.item_by_id(kind);
        let name = def.map(|def| def.name.as_str());
        set_some(lua, table, "otyp_name", name);
        set_some(lua, table, "otyp_descr", world.oc_descr(kind));
    }
    let rest = [
        ("owt", world.weight(obj).into()),
        ("quan", item.quantity.into()),
        ("spe", item.enchantment.into()),
    ];
    set_ints(lua, table, &rest);
}

/// C `obj->where` (obj.h).
fn where_of(world: &SimulationWorld, item: &ItemRecord) -> i64 {
    match item.location {
        ItemLocation::Limbo => 0,
        ItemLocation::Floor(_) => 1,
        ItemLocation::InContainer(_) => 2,
        ItemLocation::CarriedBy(who) if who == world.player_id => 3,
        ItemLocation::CarriedBy(_) => 4,
        ItemLocation::Migrating => 5,
        ItemLocation::Buried(_) => 6,
    }
}

/// The bits of its state.
// not modelled: globby and usecount, which the engine's objects do not have (M7)
// C: nhlobj.c l_obj_to_table
fn state_fields(lua: &mut State, world: &SimulationWorld, table: &Value, obj: ItemId) {
    let item = &world.arena.items[obj];
    let o = &item.obj;
    let skill = world.otyp(obj).and_then(item_skill_id);
    // two names of the same bits
    let eroded = match item.class {
        ItemClass::Potion => ("odiluted", o.odiluted.into()),
        _ => ("oeroded", item.erosion.into()),
    };
    let trapped = match world.is_poisonable(item, skill) {
        true => ("opoisoned", item.poisoned.into()),
        false => ("otrapped", item.trapped.into()),
    };
    let fields = [
        ("where", where_of(world, item)),
        ("cursed", (item.buc == Buc::Cursed).into()),
        ("blessed", (item.buc == Buc::Blessed).into()),
        ("unpaid", o.unpaid.into()),
        ("no_charge", o.no_charge.into()),
        ("known", o.known.into()),
        ("dknown", o.dknown.into()),
        ("bknown", o.bknown.into()),
        ("rknown", o.rknown.into()),
        ("tknown", item.trap_known.into()),
        eroded,
        ("oeroded2", o.oeroded2.into()),
        ("oerodeproof", item.proofed.into()),
        ("olocked", item.locked.into()),
        ("obroken", o.obroken.into()),
        trapped,
        ("recharged", item.recharged.into()),
        ("lamplit", o.lamplit.into()),
        ("greased", o.greased.into()),
        ("in_use", o.in_use.into()),
        ("bypass", o.bypass.into()),
        ("nomerge", o.nomerge.into()),
        ("how_lost", o.how_lost as i64),
        ("cknown", o.cknown.into()),
        ("lknown", o.lknown.into()),
    ];
    set_ints(lua, table, &fields);
}

/// The species of a corpse, a statue, a tin, an egg or a figurine.
// not modelled: C's corpsenm of other types, a leash's monster, a candelabrum's candles (M8)
// C: nhlobj.c l_obj_to_table
fn species_fields(lua: &mut State, world: &SimulationWorld, table: &Value, obj: ItemId) {
    let mndx = world.corpsenm(obj);
    let species = mndx.and_then(|m| world.ruleset.monsters[m].id);
    let corpsenm = species.map_or(-1, |id| id.0.into());
    nhl_add_table_entry_int(lua, table, "corpsenm", corpsenm);
    if let Some(id) = species {
        let name = pmname(id, MonGender::Neutral);
        nhl_add_table_entry_str(lua, table, "corpsenm_name", Some(name));
    }
}
