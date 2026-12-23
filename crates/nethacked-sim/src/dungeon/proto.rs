//! C's `struct proto_dungeon` (dgn_file.h): what `dungeon.lua` says of the dungeon, read field by
//! field, before anything has its place.

use nethacked_lua::{Error, Value};

use super::SLevel;
use crate::splev::lua::args::{
    field, get_table_int, get_table_int_opt, get_table_option, get_table_str, get_table_str_opt,
};
use crate::splev::lua::State;
use crate::world::SimulationWorld;

/// C dgn_file.h: the flags of a dungeon or a level, one bit each. `UNCONNECTED` is also the
/// lowest bit of [`D_ALIGN_MASK`], so the levels of a dungeon without a branch are chaotic.
pub(super) const TOWN: i32 = 0x01;
pub(super) const HELLISH: i32 = 0x02;
pub(super) const MAZELIKE: i32 = 0x04;
pub(super) const ROGUELIKE: i32 = 0x08;
pub(super) const UNCONNECTED: i32 = 0x10;
/// C dgn_file.h `D_ALIGN_MASK`: an `AM_*` mask (align.h) four bits up.
pub(super) const D_ALIGN_MASK: i32 = 0x70;

/// C dgn_file.h `LEV_LIMIT` and `BRANCH_LIMIT`.
const LEV_LIMIT: usize = 50;
const BRANCH_LIMIT: usize = 32;

/// C `TBR_*` (dgn_file.h): what the file calls the kinds of a branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TmpBranchType {
    Stair,
    NoUp,
    NoDown,
    Portal,
}

/// C `struct couple`: a base, and how many levels from it.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Couple {
    pub base: i32,
    pub rand: i32,
}

/// C `struct tmpdungeon`: what the levels and the branches ask of it later.
#[derive(Debug, Default)]
pub(super) struct TmpDungeon {
    pub name: String,
    pub flags: i32,
    pub entry_lev: i32,
    /// How many branches it holds.
    pub branches: usize,
}

/// C `struct tmplevel`.
#[derive(Debug)]
pub(super) struct TmpLevel {
    pub name: String,
    pub lev: Couple,
    pub chance: i32,
    pub rndlevs: i32,
    /// The level it is counted from, an index of `tmplevel`; C's -1 is `None`.
    pub chain: Option<usize>,
    pub flags: i32,
    pub boneschar: u8,
}

/// C `struct tmpbranch`.
#[derive(Debug)]
pub(super) struct TmpBranch {
    pub name: String,
    pub lev: Couple,
    pub chain: Option<usize>,
    pub typ: TmpBranchType,
    pub up: bool,
}

/// C `struct proto_dungeon`; `n_levs` and `n_brs` are the lengths.
#[derive(Debug, Default)]
pub(super) struct ProtoDungeon {
    pub tmpdungeon: Vec<TmpDungeon>,
    pub tmplevel: Vec<TmpLevel>,
    pub tmpbranch: Vec<TmpBranch>,
    /// The levels that are in this game, by the index of `tmplevel`.
    pub final_lev: Vec<Option<SLevel>>,
    /// The first level of the dungeon that is being placed.
    pub start: usize,
}

/// The entries of the array `list`, in the order of their numbers.
fn entries(lua: &State, list: &Value) -> Vec<Value> {
    let len = lua.len(list);
    (1..=len).map(|i| lua.get(list, &Value::Int(i))).collect()
}

/// The one character of a `bonetag`, 0 for none.
pub(super) fn boneschar(tag: Option<String>) -> u8 {
    tag.and_then(|t| t.bytes().next()).unwrap_or(0)
}

/// The words of `flags`, one string or an array of them.
// C: dungeon.c get_dgn_flags
pub(super) fn get_dgn_flags(lua: &State, table: &Value) -> Result<i32, Error> {
    const FLAGSTRS: [&str; 5] = ["town", "hellish", "mazelike", "roguelike", "unconnected"];
    const FLAGSTRS2I: [i32; 5] = [TOWN, HELLISH, MAZELIKE, ROGUELIKE, UNCONNECTED];
    let word = |v: &Value| -> Result<i32, Error> {
        let at = lua.check_option(Some(v), State::FIELD, None, &FLAGSTRS)?;
        Ok(FLAGSTRS2I[at])
    };
    match field(lua, std::slice::from_ref(table), "flags") {
        list @ Value::Table(_) => {
            let mut flags = 0;
            for (f, v) in entries(lua, &list).iter().enumerate() {
                match v {
                    Value::Str(_) => flags |= word(v)?,
                    // C's impossible, which goes on without the flag
                    _ => return Err(Error::msg(format!("flags[{f}] is not a string"))),
                }
            }
            Ok(flags)
        }
        v @ Value::Str(_) => word(&v),
        Value::Nil => Ok(0),
        _ => Err(Error::msg("flags is not an array or string")),
    }
}

/// The word of `alignment`, a mask of [`D_ALIGN_MASK`].
// C: dungeon.c get_dgn_align
pub(super) fn get_dgn_align(lua: &State, table: &Value) -> Result<i32, Error> {
    const DGNALIGNS: [&str; 5] = ["unaligned", "noalign", "lawful", "neutral", "chaotic"];
    // C align.h AM_LAWFUL 4, AM_NEUTRAL 2, AM_CHAOTIC 1
    const DGNALIGNS2I: [i32; 5] = [0, 0, 4 << 4, 2 << 4, 1 << 4];
    let args = std::slice::from_ref(table);
    let at = get_table_option(lua, args, "alignment", Some("unaligned"), &DGNALIGNS)?;
    Ok(DGNALIGNS2I[at])
}

impl ProtoDungeon {
    /// The first of the first `among` levels that is called `name`.
    fn chain(&self, among: usize, name: &str) -> Option<usize> {
        let known = &self.tmplevel[..among.min(self.tmplevel.len())];
        known.iter().position(|level| level.name == name)
    }

    /// Reads the `levels` of the dungeon `dngidx`.
    // C: dungeon.c init_dungeon_levels
    pub fn init_dungeon_levels(
        &mut self,
        world: &mut SimulationWorld,
        lua: &mut State,
        list: &Value,
        dngidx: usize,
    ) -> Result<(), Error> {
        for (f, level) in entries(lua, list).into_iter().enumerate() {
            if !matches!(level, Value::Table(_)) {
                let what = format!("dungeon[{dngidx}].levels[{f}] is not a hash");
                return Err(Error::msg(what));
            }
            let args = [level];
            let name = get_table_str(lua, &args, "name")?;
            let bonetag = get_table_str_opt(lua, world, &args, "bonetag", None)?;
            let chainlvl = get_table_str_opt(lua, world, &args, "chainlevel", None)?;
            let lev = Couple {
                base: get_table_int(lua, &args, "base")?,
                rand: get_table_int_opt(lua, &args, "range", 0)?,
            };
            let rndlevs = get_table_int_opt(lua, &args, "nlevels", 0)?;
            let chance = get_table_int_opt(lua, &args, "chance", 100)?;
            let align = get_dgn_align(lua, &args[0])?;
            let flags = get_dgn_flags(lua, &args[0])?;
            let chain =
                match chainlvl {
                    None => None,
                    Some(to) => Some(self.chain(self.tmplevel.len(), &to).ok_or_else(|| {
                        Error::msg(format!("Could not chain level {name} to {to}"))
                    })?),
                };
            self.tmplevel.push(TmpLevel {
                name,
                lev,
                chance,
                rndlevs,
                chain,
                flags: flags | align,
                boneschar: boneschar(bonetag),
            });
        }
        if self.tmplevel.len() > LEV_LIMIT {
            return Err(Error::msg("init_dungeon: too many special levels"));
        }
        Ok(())
    }

    /// Reads the `branches` of the dungeon `dngidx`; the number of them.
    // C: dungeon.c init_dungeon_branches
    pub fn init_dungeon_branches(
        &mut self,
        world: &mut SimulationWorld,
        lua: &mut State,
        list: &Value,
        dngidx: usize,
    ) -> Result<usize, Error> {
        const BRTYPES: [&str; 4] = ["stair", "portal", "no_down", "no_up"];
        const BRTYPES2I: [TmpBranchType; 4] = [
            TmpBranchType::Stair,
            TmpBranchType::Portal,
            TmpBranchType::NoDown,
            TmpBranchType::NoUp,
        ];
        let branches = entries(lua, list);
        let nbranches = branches.len();
        for (f, branch) in branches.into_iter().enumerate() {
            if !matches!(branch, Value::Table(_)) {
                let what = format!("dungeon[{dngidx}].branches[{f}] is not a hash");
                return Err(Error::msg(what));
            }
            let args = [branch];
            let name = get_table_str(lua, &args, "name")?;
            let chainlvl = get_table_str_opt(lua, world, &args, "chainlevel", None)?;
            let lev = Couple {
                base: get_table_int(lua, &args, "base")?,
                rand: get_table_int_opt(lua, &args, "range", 0)?,
            };
            let typ = get_table_option(lua, &args, "branchtype", Some("stair"), &BRTYPES)?;
            let dir = get_table_option(lua, &args, "direction", Some("down"), &["up", "down"])?;
            let chain = match chainlvl {
                None => None,
                Some(to) => {
                    // C's bound: `bi < pd->n_levs + f - 1`
                    let among = (self.tmplevel.len() + f).saturating_sub(1);
                    Some(self.chain(among, &to).ok_or_else(|| {
                        Error::msg(format!("Could not chain branch {name} to level {to}"))
                    })?)
                }
            };
            self.tmpbranch.push(TmpBranch {
                name,
                lev,
                chain,
                typ: BRTYPES2I[typ],
                up: dir == 0,
            });
        }
        if self.tmpbranch.len() > BRANCH_LIMIT {
            return Err(Error::msg("init_dungeon: too many branches"));
        }
        Ok(nbranches)
    }
}
