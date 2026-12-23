//! C `dungeon.c`: the making of the dungeon of one game from `dungeon.lua`. D1's.

use nethacked_arena::DLevel;
use nethacked_data::roles::role_stats;
use nethacked_lua::{Error, Value};

use super::place::{MAXDUNGEON, MAXLEVEL};
use super::proto::{
    boneschar, get_dgn_align, get_dgn_flags, ProtoDungeon, TmpDungeon, HELLISH, MAZELIKE,
    ROGUELIKE, UNCONNECTED,
};
use super::{Branch, BranchType, DFlags, DgnTopology, Dungeon, DungeonDef};
use crate::shk::on_level;
use crate::splev::lua::args::{
    field, get_table_int, get_table_int_opt, get_table_str, get_table_str_opt,
};
use crate::splev::lua::{LoadError, State};
use crate::world::SimulationWorld;

/// C dungeon.c `level_map[]`: the levels the topology knows, by the name of the file.
type LevelSpec = fn(&mut DgnTopology) -> &mut DLevel;
const LEVEL_MAP: [(&str, LevelSpec); 26] = [
    ("air", |t| &mut t.air_level),
    ("asmodeus", |t| &mut t.asmodeus_level),
    ("astral", |t| &mut t.astral_level),
    ("baalz", |t| &mut t.baalzebub_level),
    ("bigrm", |t| &mut t.bigroom_level),
    ("castle", |t| &mut t.stronghold_level),
    ("earth", |t| &mut t.earth_level),
    ("fakewiz1", |t| &mut t.portal_level),
    ("fire", |t| &mut t.fire_level),
    ("juiblex", |t| &mut t.juiblex_level),
    ("knox", |t| &mut t.knox_level),
    ("medusa", |t| &mut t.medusa_level),
    ("oracle", |t| &mut t.oracle_level),
    ("orcus", |t| &mut t.orcus_level),
    ("rogue", |t| &mut t.rogue_level),
    ("sanctum", |t| &mut t.sanctum_level),
    ("valley", |t| &mut t.valley_level),
    ("water", |t| &mut t.water_level),
    ("wizard1", |t| &mut t.wiz1_level),
    ("wizard2", |t| &mut t.wiz2_level),
    ("wizard3", |t| &mut t.wiz3_level),
    ("minend", |t| &mut t.mineend_level),
    ("soko1", |t| &mut t.sokoend_level),
    ("x-strt", |t| &mut t.qstart_level),
    ("x-loca", |t| &mut t.qlocate_level),
    ("x-goal", |t| &mut t.nemesis_level),
];

/// The level of a dungeon by which it is entered: `entry` counts from the bottom when it is
/// negative, 0 is the top.
// C: dungeon.c init_dungeon_set_entry
fn init_dungeon_set_entry(dungeon: &mut DungeonDef, dgn_entry: i32) {
    let num = i32::from(dungeon.num_dunlevs);
    let entry = match dgn_entry {
        ..=-1 => (num + dgn_entry + 1).max(1),
        0 => 1,
        1.. => dgn_entry.min(num),
    };
    dungeon.entry_lev = entry as i16;
}

impl Dungeon {
    /// C `fixup_level_locations()`: the levels and dungeons that are asked for by name, the
    /// quest's files by the hero's role (`filecode`), and Fort Ludios's branch, whose first end
    /// is nowhere until its portal is made.
    // C: dungeon.c fixup_level_locations
    fn fixup_level_locations(&mut self, filecode: &str) {
        for (lev_name, lev_spec) in LEVEL_MAP {
            let Some(at) = self.find_level_at(lev_name) else {
                continue;
            };
            let dlevel = self.sp_levchn[at].dlevel;
            *lev_spec(&mut self.topology) = dlevel;
            if let Some(what) = lev_name.strip_prefix('x') {
                self.sp_levchn[at].proto = format!("{filecode}{what}");
            } else if on_level(&dlevel, &self.topology.knox_level) {
                let br = self
                    .branches
                    .iter()
                    .find(|br| on_level(&br.end2, &dlevel))
                    .copied();
                if let Some(mut br) = br {
                    br.end1.dnum = self.dungeons.len() as i16;
                    // adjust the branch's position on the list
                    self.insert_branch(br, true);
                }
            }
        }
        self.topology.quest_dnum = self.dname_to_dnum("The Quest");
        self.topology.sokoban_dnum = self.dname_to_dnum("Sokoban");
        self.topology.mines_dnum = self.dname_to_dnum("The Gnomish Mines");
        self.topology.tower_dnum = self.dname_to_dnum("Vlad's Tower");
        self.topology.tutorial_dnum = self.dname_to_dnum("The Tutorial");
        // the dummy surface level is there to make Earth's depth -1, not 0
        if let Some(at) = self.find_level_at("dummy") {
            let dummy = self.sp_levchn[at].dlevel;
            let levels = i32::from(self.dunlevs_in_dungeon(dummy));
            let dungeon = &mut self.dungeons[dummy.dnum as usize];
            if levels > 1 - dungeon.depth_start {
                dungeon.depth_start -= 1;
            }
        }
    }
}

impl SimulationWorld {
    /// C `init_dungeons()`: the dungeon of one game, from the game's own `dungeon.lua`. Every
    /// draw is C's: the shuffle of `nhlib.lua`, whether each dungeon and level is in the game,
    /// the lengths, the places, the tune. A mistake in the file ends the program, as in C.
    // C: dungeon.c init_dungeons
    pub fn init_dungeons(&mut self) {
        match self.make_dungeon() {
            Ok(dungeon) => self.dungeon = dungeon,
            Err(error) => panic!("dungeon.lua: {error}"),
        }
    }

    /// `init_dungeons` up to its result.
    // C: dungeon.c init_dungeons
    fn make_dungeon(&mut self) -> Result<Dungeon, LoadError> {
        let mut lua = self.nhl_init()?;
        self.nhl_loadlua(&mut lua, "dungeon.lua")?;
        let list = lua.global("dungeon");
        if !matches!(list, Value::Table(_)) {
            return Err(Error::msg("dungeon is not a lua table").into());
        }
        if lua.len(&list) >= MAXDUNGEON as i64 {
            return Err(Error::msg("init_dungeons: too many dungeons").into());
        }
        let (mut d, mut pd) = (Dungeon::default(), ProtoDungeon::default());
        let mut key = Value::Nil;
        while let Some((next, table)) = lua.next(&list, &key) {
            key = next;
            self.init_dungeon(&mut lua, &table, &mut d, &mut pd)?;
        }
        self.init_castle_tune(&mut d);
        let role = role_stats(&self.role_name);
        // C roles[].filecode: the first three letters of the role's name
        d.fixup_level_locations(role.map_or("x", |role| &role.name[..3]));
        self.nhl_done(lua);
        Ok(d)
    }

    /// One turn of `init_dungeons`' loop: a dungeon, its levels and their places.
    // C: dungeon.c init_dungeons
    fn init_dungeon(
        &mut self,
        lua: &mut State,
        table: &Value,
        d: &mut Dungeon,
        pd: &mut ProtoDungeon,
    ) -> Result<(), Error> {
        let i = d.dungeons.len();
        if !matches!(table, Value::Table(_)) {
            return Err(Error::msg(format!("dungeon[{i}] is not a lua table")));
        }
        if !self.init_dungeon_dungeons(lua, table, d, pd)? {
            return Ok(());
        }
        for cl in pd.final_lev.len()..pd.tmplevel.len() {
            self.init_level(i, cl, pd);
        }
        if !self.place_level(pd.start, d, pd) {
            return Err(Error::msg("init_dungeon:  couldn't place levels"));
        }
        for level in pd.final_lev[pd.start..].iter().flatten() {
            d.add_level(level.clone());
        }
        pd.start = pd.tmplevel.len();
        Ok(())
    }

    /// C `init_dungeon_dungeons(L, pd, dngidx)`: a dungeon from its table; false for one that is
    /// not in this game.
    // not modelled: the debug mode, which leaves out no dungeon and draws nothing for it (M8)
    // C: dungeon.c init_dungeon_dungeons
    fn init_dungeon_dungeons(
        &mut self,
        lua: &mut State,
        table: &Value,
        d: &mut Dungeon,
        pd: &mut ProtoDungeon,
    ) -> Result<bool, Error> {
        let (dngidx, args) = (d.dungeons.len(), std::slice::from_ref(table));
        let mut dungeon = DungeonDef {
            dname: get_table_str(lua, args, "name")?,
            boneid: boneschar(get_table_str_opt(lua, self, args, "bonetag", None)?),
            proto: get_table_str_opt(lua, self, args, "protofile", None)?.unwrap_or_default(),
            ..DungeonDef::default()
        };
        let base = get_table_int(lua, args, "base")?;
        let range = get_table_int_opt(lua, args, "range", 0)?;
        let align = get_dgn_align(lua, table)?;
        let entry_lev = get_table_int_opt(lua, args, "entry", 0)?;
        let chance = get_table_int_opt(lua, args, "chance", 100)?;
        let flags = get_dgn_flags(lua, table)?;
        dungeon.fill_lvl = get_table_str_opt(lua, self, args, "lvlfill", None)?.unwrap_or_default();
        dungeon.themerms =
            get_table_str_opt(lua, self, args, "themerooms", None)?.unwrap_or_default();
        if chance != 0 && chance <= self.rn2(100) as i32 {
            return Ok(false);
        }
        let branches = self.init_dungeon_lists(lua, table, pd, dngidx)?;
        pd.tmpdungeon.push(TmpDungeon {
            name: dungeon.dname.clone(),
            flags,
            entry_lev,
            branches,
        });
        let num = match range {
            0 => base,
            range => self.rn1(range as u32, base),
        };
        dungeon.num_dunlevs = num as i16;
        dungeon.flags = DFlags {
            town: false,
            hellish: flags & HELLISH != 0,
            maze_like: flags & MAZELIKE != 0,
            rogue_like: flags & ROGUELIKE != 0,
            // C keeps three bits of a mask that is four bits up: always 0
            align: (align & 0x07) as u8,
            unconnected: flags & UNCONNECTED != 0,
        };
        self.init_dungeon_place(dungeon, d, pd);
        Ok(true)
    }

    /// The `levels` and `branches` of the dungeon `dngidx`; the number of the branches.
    // C: dungeon.c init_dungeon_dungeons
    fn init_dungeon_lists(
        &mut self,
        lua: &mut State,
        table: &Value,
        pd: &mut ProtoDungeon,
        dngidx: usize,
    ) -> Result<usize, Error> {
        let args = std::slice::from_ref(table);
        let not_array = |what| {
            Error::msg(format!(
                "dungeon[{dngidx}].{what} is not an array of hashes"
            ))
        };
        match field(lua, args, "levels") {
            list @ Value::Table(_) => pd.init_dungeon_levels(self, lua, &list, dngidx)?,
            Value::Nil => {}
            _ => return Err(not_array("levels")),
        }
        match field(lua, args, "branches") {
            list @ Value::Table(_) => pd.init_dungeon_branches(self, lua, &list, dngidx),
            Value::Nil => Ok(0),
            _ => Err(not_array("branches")),
        }
    }

    /// The end of `init_dungeon_dungeons`: the ledger, the entry and the depth of a new dungeon.
    // C: dungeon.c init_dungeon_dungeons
    fn init_dungeon_place(&mut self, mut dungeon: DungeonDef, d: &mut Dungeon, pd: &ProtoDungeon) {
        let dngidx = d.dungeons.len();
        match d.dungeons.last() {
            None => {
                dungeon.depth_start = 1;
                dungeon.dunlev_ureached = 1;
            }
            Some(last) => {
                dungeon.ledger_start = last.ledger_start + i32::from(last.num_dunlevs);
            }
        }
        init_dungeon_set_entry(&mut dungeon, pd.tmpdungeon[dngidx].entry_lev);
        let unconnected = dungeon.flags.unconnected;
        d.dungeons.push(dungeon);
        if unconnected {
            d.dungeons[dngidx].depth_start = 1;
        } else if dngidx != 0 {
            self.init_dungeon_set_depth(d, pd, dngidx);
        }
        let dungeon = &mut d.dungeons[dngidx];
        dungeon.num_dunlevs = dungeon.num_dunlevs.min(MAXLEVEL as i16);
    }

    /// C `init_dungeon_set_depth(pd, dngidx)`: the depth of a dungeon's top, from that of the
    /// level its branch leaves; a portal stays on its depth.
    // C: dungeon.c init_dungeon_set_depth
    fn init_dungeon_set_depth(&mut self, d: &mut Dungeon, pd: &ProtoDungeon, dngidx: usize) {
        let entry_lev = d.dungeons[dngidx].entry_lev;
        let br = self.add_branch(dngidx, entry_lev, d, pd);
        let (from_depth, from_up) = match br.end1.dnum as usize == dngidx {
            true => (d.depth(br.end2), !br.end1_up),
            false => (d.depth(br.end1), br.end1_up),
        };
        let step = match (br.typ, from_up) {
            (BranchType::Portal, _) => 0,
            (_, true) => -1,
            (_, false) => 1,
        };
        d.dungeons[dngidx].depth_start = from_depth + step - (i32::from(entry_lev) - 1);
    }

    /// C `init_castle_tune()`: five notes from A to G.
    // C: dungeon.c init_castle_tune
    fn init_castle_tune(&mut self, d: &mut Dungeon) {
        d.tune = (0..5)
            .map(|_| char::from(b'A' + self.rn2(7) as u8))
            .collect();
    }

    /// `extract_first`: the list already holds the branch of this `id`.
    // C: dungeon.c insert_branch
    pub fn insert_branch(&mut self, new_branch: Branch, extract_first: bool) {
        self.dungeon.insert_branch(new_branch, extract_first);
    }
}
