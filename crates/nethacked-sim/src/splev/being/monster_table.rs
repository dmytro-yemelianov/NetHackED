//! `des.monster`: what a level file says of a monster.

use nethacked_arena::MApType;
use nethacked_data::mondata;
use nethacked_lua::{Error, Value};

use super::align::get_table_align;
use super::monster::Monster;
use super::readers::{get_table_monclass, get_table_montype};
use super::{named_at, one_letter, packed, State};
use crate::mon_types::MmFlags;
use crate::splev::lua::args::{
    field, get_table_boolean_opt, get_table_int_opt, get_table_str_opt, lcheck_param_table,
    nhl_error,
};
use crate::splev::lua::coord::get_table_xy_or_coord;
use crate::splev::lua::level::BOOL_RANDOM;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// `invent_carrying_monster` puts on what it was given.
    // C: sp_lev.c spo_end_moninvent
    fn spo_end_moninvent(&mut self) {
        if let Some(mon) = self.making_mut().invent_carrying_monster {
            self.with_events(|w, events| w.m_dowear(mon, true, events));
        }
        self.making_mut().invent_carrying_monster = None;
    }

    /// The monster of a name alone: a letter is a class. An unknown name is a random monster.
    // C: part of lspo_monster (sp_lev.c)
    fn named_monster(&mut self, name: &str) -> Monster {
        let mut m = Monster {
            class: one_letter(name),
            ..Monster::default()
        };
        if m.class.is_none() {
            let found = self.find_montype(name);
            m.id = found.map(|(id, _)| id);
            m.female = match found {
                Some((_, female)) => female,
                None => self.rn2(2) != 0,
            };
        }
        m
    }
}

/// `des.monster()`, `des.monster("D")`, `des.monster("giant eel", 11, 6)`,
/// `des.monster("hill giant", {8, 6})` and
/// `des.monster({ id = "giant mimic", appear_as = "obj:boulder" })`.
// C: sp_lev.c lspo_monster
pub fn lspo_monster(
    lua: &mut State,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.create_des_coder();
    let (mut m, at) = match args.as_slice() {
        [Value::Str(_)] | [Value::Str(_), Value::Table(_)] | [_, _, _] => {
            let (name, at) = named_at(lua, &args)?;
            args.clear();
            (world.named_monster(&name), at)
        }
        _ => {
            lcheck_param_table(lua, &mut args)?;
            table_monster(lua, world, &args)?
        }
    };
    m.coord = packed(at);
    if let (Some(id), None) = (m.id, m.class) {
        m.class = Some(world.ruleset.monsters[id].glyph);
    }
    let croom = world.coder_croom();
    let made = world.with_events(|w, events| w.create_monster(&m, croom, events));
    made.map_err(|e| nhl_error(lua, &e.to_string()))?;
    let inventory = field(lua, &args, "inventory");
    // an inventory that is no function leaves the carrier as it is
    if m.custom_invent && matches!(inventory, Value::Function(_)) {
        lua.call(world, &inventory, Vec::new())?;
        world.spo_end_moninvent();
    }
    Ok(Vec::new())
}

/// The monster of a table and its place.
// C: part of lspo_monster (sp_lev.c)
fn table_monster(
    lua: &mut State,
    world: &mut SimulationWorld,
    args: &[Value],
) -> Result<(Monster, (i64, i64)), Error> {
    let peaceful = get_table_boolean_opt(lua, args, "peaceful", BOOL_RANDOM)?;
    let asleep = get_table_boolean_opt(lua, args, "asleep", BOOL_RANDOM)?;
    let name = get_table_str_opt(lua, world, args, "name", None)?;
    let sp_amask = get_table_align(lua, args)?;
    let female = get_table_boolean_opt(lua, args, "female", BOOL_RANDOM)?;
    let is = |name| Ok::<_, Error>(get_table_boolean_opt(lua, args, name, 0)? != 0);
    let count = |name| get_table_int_opt(lua, args, name, 0);
    let mut m = Monster {
        peaceful,
        asleep,
        name,
        sp_amask,
        invis: is("invisible")?,
        cancelled: is("cancelled")?,
        revived: is("revived")?,
        avenge: is("avenge")?,
        fleeing: count("fleeing")?,
        blinded: count("blinded")?,
        paralyzed: count("paralyzed")?,
        stunned: is("stunned")?,
        confused: is("confused")?,
        waiting: is("waiting")?,
        m_lev_adj: count("m_lev_adj")?,
        ..Monster::default()
    };
    let keep_default_invent = get_table_boolean_opt(lua, args, "keep_default_invent", -1)?;
    m.mm_flags = table_mm_flags(lua, args)?;
    m.appear = table_appearance(lua, world, args)?;
    let at = get_table_xy_or_coord(lua, args)?;

    let found = get_table_montype(lua, world, args)?;
    m.id = found.map(|(id, _)| id);
    m.female = match found {
        // the file's sex counts unless the species has only one
        Some((id, mgend)) => {
            let def = &world.ruleset.monsters[id];
            let one_sex = mondata::is_female(def) || mondata::is_male(def);
            match female {
                BOOL_RANDOM => mgend,
                _ if one_sex => mgend,
                female => female != 0,
            }
        }
        None => female > 0,
    };
    m.class = get_table_monclass(lua, args)?;
    m.custom_invent = field(lua, args, "inventory") != Value::Nil;
    m.default_invent = match m.custom_invent {
        true => keep_default_invent == 1,
        false => keep_default_invent != 0,
    };
    Ok((m, at))
}

// C: part of lspo_monster (sp_lev.c)
fn table_mm_flags(lua: &State, args: &[Value]) -> Result<MmFlags, Error> {
    let mut mm_flags = MmFlags::NONE;
    for (name, defval, flag) in [
        ("tail", 1, MmFlags::NOTAIL),
        ("group", 1, MmFlags::NOGRP),
        ("adjacentok", 0, MmFlags::ADJACENTOK),
        ("ignorewater", 0, MmFlags::IGNOREWATER),
        ("countbirth", 1, MmFlags::NOCOUNTBIRTH),
    ] {
        // each flag is the opposite of the field's default
        if (get_table_boolean_opt(lua, args, name, defval)? != 0) != (defval != 0) {
            mm_flags = mm_flags | flag;
        }
    }
    Ok(mm_flags)
}

/// `appear_as`: `obj:`, `mon:` or `ter:` and the name.
// C: part of lspo_monster (sp_lev.c)
fn table_appearance(
    lua: &mut State,
    world: &mut SimulationWorld,
    args: &[Value],
) -> Result<Option<(MApType, String)>, Error> {
    let Some(mappear) = get_table_str_opt(lua, world, args, "appear_as", None)? else {
        return Ok(None);
    };
    let kinds = [
        ("obj:", MApType::Object),
        ("mon:", MApType::Monster),
        ("ter:", MApType::Furniture),
    ];
    let found = kinds.into_iter().find_map(|(kind, appear)| {
        let look = mappear.strip_prefix(kind)?;
        Some((appear, look.to_owned()))
    });
    let unknown = || nhl_error(lua, "Unknown appear_as type");
    found.ok_or_else(unknown).map(Some)
}
