//! The fields only `des.monster` and `des.object` read.

use nethacked_data::{mondata, MonGender, MonsterSpeciesId, PMNAMES};
use nethacked_lua::{Error, Value};

use super::{one_letter, State};
use crate::mkobj::species::Mndx;
use crate::splev::lua::args::{field, get_table_name_opt, get_table_option, nhl_error};
use crate::wish::names::name_to_mon;
use crate::world::SimulationWorld;

/// The letter of the field `class`; `None` is C's -1.
// C: sp_lev.c get_table_monclass
pub(super) fn get_table_monclass(lua: &State, args: &[Value]) -> Result<Option<char>, Error> {
    let s = get_table_name_opt(lua, args, "class", None)?;
    Ok(s.and_then(|s| one_letter(&s)))
}

/// The species of the field `id` and whether it is a female; an unknown name is an error.
// C: sp_lev.c get_table_montype
pub(super) fn get_table_montype(
    lua: &State,
    world: &mut SimulationWorld,
    args: &[Value],
) -> Result<Option<(Mndx, bool)>, Error> {
    let Some(s) = get_table_name_opt(lua, args, "id", None)? else {
        return Ok(None);
    };
    let found = world.find_montype(&s);
    let unknown = || nhl_error(lua, "Unknown monster id");
    found.ok_or_else(unknown).map(Some)
}

/// The integer field `name`; `rndval` when it is nil or "random".
// C: sp_lev.c get_table_int_or_random
pub(super) fn get_table_int_or_random(
    lua: &State,
    args: &[Value],
    name: &str,
    rndval: i32,
) -> Result<i32, Error> {
    let v = field(lua, args, name);
    let tmp = match &v {
        Value::Nil => return Ok(rndval),
        Value::Int(_) | Value::Float(_) => None,
        Value::Str(_) if lua.check_int(Some(&v), State::FIELD).is_ok() => None,
        Value::Str(s) => Some(format!("\"{}\"", String::from_utf8_lossy(s))),
        _ => Some("<Null>".to_owned()),
    };
    match tmp {
        None => Ok(lua.check_int(Some(&v), State::FIELD)? as i32),
        // typed: C compares the word (sp_lev.c:3424)
        Some(tmp) if tmp.eq_ignore_ascii_case("\"random\"") => Ok(rndval),
        Some(tmp) => {
            let text = format!("Expected integer or \"random\" for \"{name}\", got {tmp}");
            Err(nhl_error(lua, &text))
        }
    }
}

/// C's `curse_state`: the place of the word in the list.
// C: sp_lev.c get_table_buc
pub(super) fn get_table_buc(lua: &State, args: &[Value]) -> Result<usize, Error> {
    let bucs = [
        "random",
        "blessed",
        "uncursed",
        "cursed",
        "not-cursed",
        "not-uncursed",
        "not-blessed",
    ];
    get_table_option(lua, args, "buc", Some("random"), &bucs)
}

/// The species one of whose three names is `montype`, the first in C's order.
// C: part of lspo_object (sp_lev.c)
pub(super) fn species_called(world: &SimulationWorld, montype: &str) -> Option<Mndx> {
    let called = |id: &MonsterSpeciesId| {
        let names = PMNAMES[id.index()].iter().flatten();
        names
            .into_iter()
            // typed: C compares the names (sp_lev.c:3692)
            .any(|name| name.eq_ignore_ascii_case(montype))
    };
    world.species_index(MonsterSpeciesId::all().find(called)?)
}

impl SimulationWorld {
    /// The species `s` names and whether it is a female: by the species, else by the name,
    /// else by chance.
    // C: sp_lev.c find_montype
    pub(super) fn find_montype(&mut self, s: &str) -> Option<(Mndx, bool)> {
        let mut mgend = Some(MonGender::Neutral);
        let id = name_to_mon(s.as_bytes(), &mut mgend)?;
        let i = self.species_index(id)?;
        let def = &self.ruleset.monsters[i];
        let female = match mgend {
            _ if mondata::is_female(def) => true,
            _ if mondata::is_male(def) => false,
            Some(MonGender::Female) => true,
            Some(MonGender::Male) => false,
            _ => self.rn2(2) != 0,
        };
        Some((i, female))
    }
}
