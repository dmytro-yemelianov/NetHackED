//! `des.object`: what a level file says of an object.

use nethacked_data::{ItemClass, ItemKindId, ItemKindId as K};
use nethacked_lua::{Error, Value};
use nethacked_types::{CORPSTAT_FEMALE, CORPSTAT_HISTORIC, CORPSTAT_MALE};

use super::object::{Object, SPE_RANDOM};
use super::object_name::{def_char_to_objclass, kind_by_name};
use super::readers::{get_table_buc, get_table_int_or_random, species_called};
use super::{is_monclass, named_at, one_letter, packed, State};
use crate::makemon::ClassPick;
use crate::splev::lua::args::{
    field, get_table_boolean_opt, get_table_int_opt, get_table_name_opt, get_table_str_opt,
    lcheck_param_table, nhl_error,
};
use crate::splev::lua::coord::get_table_xy_or_coord;
use crate::splev::lua::nhl_push_obj;
use crate::world::SimulationWorld;

/// The letter of the field `class`; `None` is C's -1.
fn class_letter(lua: &State, args: &[Value]) -> Result<Option<char>, Error> {
    let s = get_table_name_opt(lua, args, "class", None)?;
    Ok(s.and_then(|s| one_letter(&s)))
}

/// The class of the field `class`. A letter that is no class is an error of the file; C takes
/// it as a number.
// C: sp_lev.c get_table_objclass
pub fn get_table_objclass(lua: &mut State, args: &[Value]) -> Result<Option<ItemClass>, Error> {
    let Some(letter) = class_letter(lua, args)? else {
        return Ok(None);
    };
    let unknown = || nhl_error(lua, &format!("unexpected object class '{letter}'"));
    def_char_to_objclass(letter).ok_or_else(unknown).map(Some)
}

/// The type of the field `id`; `None` is C's `STRANGE_OBJECT`.
// C: sp_lev.c get_table_objtype
pub fn get_table_objtype(lua: &mut State, args: &[Value]) -> Result<Option<ItemKindId>, Error> {
    let Some(s) = get_table_name_opt(lua, args, "id", None)?.filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let oclass = class_letter(lua, args)?;
    // not modelled: a type by its look of this game, for which the world is needed (M8)
    let found = kind_by_name(&nethacked_data::Ruleset::vanilla(), &s, oclass);
    let unknown = || nhl_error(lua, "Unknown object id");
    found.ok_or_else(unknown).map(Some)
}

/// `find_objtype` with C's error; `None` is C's `STRANGE_OBJECT`.
// C: part of find_objtype (sp_lev.c)
fn objtype(
    lua: &State,
    world: &SimulationWorld,
    s: Option<&str>,
    oclass: Option<char>,
) -> Result<Option<K>, Error> {
    let Some(s) = s.filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let unknown = || nhl_error(lua, "Unknown object id");
    let found = world.find_objtype(s, oclass);
    found.ok_or_else(unknown).map(Some)
}

impl SimulationWorld {
    // C: sp_lev.c spo_pop_container
    fn spo_pop_container(&mut self) {
        let making = self.making_mut();
        if making.container_idx > 0 {
            making.container_idx -= 1;
            making.container_obj[making.container_idx] = None;
        }
    }
}

/// `des.object()`, `des.object("sack")`, `des.object("scimitar", 6, 7)`,
/// `des.object("scimitar", {6, 7})`, `des.object({ class = "%" })` and
/// `des.object({ id = "boulder", x = 3, y = 12 })`. It gives the object back.
// C: sp_lev.c lspo_object
pub fn lspo_object(
    lua: &mut State,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.create_des_coder();
    let number = |v: &Value| matches!(v, Value::Int(_) | Value::Float(_));
    let named = match args.as_slice() {
        [Value::Str(_)] | [Value::Str(_), Value::Table(_)] => true,
        [_, x, y] => number(x) && number(y),
        _ => false,
    };
    let (mut o, at) = if named {
        let (name, at) = named_at(lua, &args)?;
        args.clear();
        let mut o = Object {
            class: one_letter(&name),
            ..Object::default()
        };
        if o.class.is_none() {
            o.id = objtype(lua, world, Some(&name), None)?;
        }
        (o, at)
    } else {
        lcheck_param_table(lua, &mut args)?;
        table_object(lua, world, &args)?
    };
    o.coord = packed(at);
    if let (None, Some(id)) = (o.class, o.id) {
        let def = world.ruleset.item_by_id(id);
        o.class = def.map(|def| def.class.symbol());
    }
    object_species(lua, world, &args, &mut o)?;
    let contents = field(lua, &args, "contents");
    o.content = world.making_mut().container_idx > 0;
    o.container = contents != Value::Nil;

    let otmp = make_objects(lua, world, &o)?;
    if let Value::Function(_) = contents {
        let obj = nhl_push_obj(lua, world, otmp);
        lua.call(world, &contents, vec![obj])?;
    }
    if o.container {
        world.spo_pop_container();
    }
    Ok(vec![nhl_push_obj(lua, world, otmp)])
}

/// One object, or `quantity` of them when they make no stack; the last one.
// C: part of lspo_object (sp_lev.c)
fn make_objects(
    lua: &State,
    world: &mut SimulationWorld,
    o: &Object,
) -> Result<Option<nethacked_arena::ItemId>, Error> {
    let stacks = |id| {
        let def = world.ruleset.item_by_id(id);
        def.is_some_and(|def| crate::mkobj::kinds::oc_merge(def.class, Some(id)))
    };
    let several = o.id.is_some_and(|id| !stacks(id));
    let count = if several { o.quan.max(1) } else { 1 };
    let croom = world.coder_croom();
    let mut otmp = None;
    for _ in 0..count {
        let made = world.with_events(|w, events| w.create_object(o, croom, events));
        otmp = made.map_err(|e| nhl_error(lua, &e.to_string()))?;
    }
    Ok(otmp)
}

/// The object of a table and its place.
// C: part of lspo_object (sp_lev.c)
fn table_object(
    lua: &mut State,
    world: &mut SimulationWorld,
    args: &[Value],
) -> Result<(Object, (i64, i64)), Error> {
    let spe = get_table_int_or_random(lua, args, "spe", SPE_RANDOM)?;
    let curse_state = get_table_buc(lua, args)?;
    let name = get_table_str_opt(lua, world, args, "name", None)?;
    let is = |name| Ok::<_, Error>(get_table_boolean_opt(lua, args, name, 0)? != 0);
    let boolean = |name| get_table_boolean_opt(lua, args, name, -1);
    let o = Object {
        spe,
        curse_state,
        name,
        quan: get_table_int_or_random(lua, args, "quantity", -1)?,
        buried: is("buried")?,
        lit: is("lit")?,
        eroded: get_table_int_opt(lua, args, "eroded", 0)?,
        locked: boolean("locked")?,
        trapped: boolean("trapped")?,
        tknown: boolean("trap_known")?,
        recharged: get_table_int_opt(lua, args, "recharged", 0)?,
        greased: is("greased")?,
        broken: is("broken")?,
        achievement: is("achievement")?,
        ..Object::default()
    };
    let at = get_table_xy_or_coord(lua, args)?;
    let class = class_letter(lua, args)?;
    let id = get_table_name_opt(lua, args, "id", None)?;
    let id = objtype(lua, world, id.as_deref(), class)?;
    Ok((Object { id, class, ..o }, at))
}

/// The species of a statue, egg, corpse, tin or figurine, and what C keeps in its `spe`.
// C: part of lspo_object (sp_lev.c)
fn object_species(
    lua: &mut State,
    world: &mut SimulationWorld,
    args: &[Value],
    o: &mut Object,
) -> Result<(), Error> {
    let Some(id @ (K::STATUE | K::EGG | K::CORPSE | K::TIN | K::FIGURINE)) = o.id else {
        return Ok(());
    };
    let mut food = None;
    if let Some(montype) = get_table_str_opt(lua, world, args, "montype", None)? {
        food = without_species(id, &montype);
        if food.is_none() {
            let pm = species_of_montype(world, &montype);
            o.corpsenm = Some(pm.ok_or_else(|| nhl_error(lua, "Unknown montype"))?);
        }
    }
    let is = |name| Ok::<_, Error>(get_table_boolean_opt(lua, args, name, 0)? != 0);
    o.spe = match id {
        K::STATUE | K::CORPSE => {
            let mut lflags = 0;
            for (name, flag) in [
                ("historic", CORPSTAT_HISTORIC),
                ("male", CORPSTAT_MALE),
                ("female", CORPSTAT_FEMALE),
            ] {
                if is(name)? {
                    lflags |= i32::from(flag);
                }
            }
            lflags
        }
        K::EGG => is("laid_by_you")?.into(),
        _ => food.unwrap_or(0),
    };
    Ok(())
}

/// The `spe` of a tin or egg whose `montype` is no species: spinach, or nothing in it.
// C: part of lspo_object (sp_lev.c)
fn without_species(id: K, montype: &str) -> Option<i32> {
    // typed: C compares the words (sp_lev.c:3678)
    let spinach = montype.eq_ignore_ascii_case("spinach");
    let empty = montype.eq_ignore_ascii_case("empty");
    match id {
        K::TIN if spinach => Some(1),
        K::TIN | K::EGG if empty => Some(0),
        _ => None,
    }
}

// C: part of lspo_object (sp_lev.c)
fn species_of_montype(world: &mut SimulationWorld, montype: &str) -> Option<usize> {
    match one_letter(montype).filter(|c| is_monclass(*c)) {
        Some(class) => {
            let pick = ClassPick {
                nogen: true,
                ignore: true,
                ..ClassPick::default()
            };
            world.mkclass(class, pick)
        }
        None => species_called(world, montype),
    }
}
