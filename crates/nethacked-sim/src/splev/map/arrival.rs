//! C `sp_lev.c`: the regions of arrival, of a branch and of a portal, and the zones they are
//! kept out of. `fixup_special` uses them when the file has ended.

use nethacked_dungeon::room::ExclusionZone;
use nethacked_lua::{Error, Lua, Value};
use nethacked_types::LevelRegionType::{self, *};

use crate::splev::lua::args::{
    get_table_boolean_opt, get_table_int_opt, get_table_option, get_table_str_opt,
    lcheck_param_table,
};
use crate::splev::lua::coord::{get_table_region, sp_coord_pack};
use crate::splev::lua::location::{ANY_LOC, NO_LOC_WARN};
use crate::splev::{LevRegion, RegionArea};
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The rectangle as the level's coordinates.
    fn located_area(&mut self, a: RegionArea) -> RegionArea {
        let (x1, y1) = self.get_location((a.x1, a.y1), ANY_LOC, None);
        let (x2, y2) = self.get_location((a.x2, a.y2), ANY_LOC, None);
        RegionArea { x1, y1, x2, y2 }
    }

    // C: sp_lev.c levregion_add
    fn levregion_add(&mut self, mut lregion: LevRegion) {
        if !lregion.in_islev {
            lregion.inarea = self.located_area(lregion.inarea);
        }
        if !lregion.del_islev {
            lregion.delarea = self.located_area(lregion.delarea);
        }
        self.making_mut().lregions.push(lregion);
    }
}

/// The fields `region`, `exclude`, `region_islev` and `exclude_islev`.
// C: sp_lev.c l_get_lregion
fn l_get_lregion(lua: &Lua<SimulationWorld>, args: &[Value]) -> Result<LevRegion, Error> {
    let area = |name, optional| {
        let given = get_table_region(lua, args, name, optional)?;
        let [x1, y1, x2, y2] = given.map_or([-1; 4], |r| r.map(|v| v as i32));
        Ok::<_, Error>(RegionArea { x1, y1, x2, y2 })
    };
    let (inarea, delarea) = (area("region", false)?, area("exclude", true)?);
    let in_islev = get_table_boolean_opt(lua, args, "region_islev", 0)? != 0;
    let del_islev = get_table_boolean_opt(lua, args, "exclude_islev", 0)? != 0;
    Ok(LevRegion {
        inarea,
        delarea,
        in_islev,
        // without `exclude` the area -1, -1, -1, -1 stays off the map
        del_islev: del_islev || delarea.x1 < 0,
        ..LevRegion::default()
    })
}

/// C `lspo_teleport_region(L)`: `des.teleport_region`.
// C: sp_lev.c lspo_teleport_region
pub fn lspo_teleport_region(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    const TELEDIRS: [&str; 3] = ["both", "down", "up"];
    const TELEDIRS2I: [LevelRegionType; 3] = [Tele, DownTele, UpTele];
    world.create_des_coder();
    lcheck_param_table(lua, &mut args)?;
    let mut lregion = l_get_lregion(lua, &args)?;
    lregion.rtype = TELEDIRS2I[get_table_option(lua, &args, "dir", Some("both"), &TELEDIRS)?];
    world.levregion_add(lregion);
    Ok(Vec::new())
}

/// C `lspo_levregion(L)`: `des.levregion`.
// C: sp_lev.c lspo_levregion
pub fn lspo_levregion(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    const TYPES: [&str; 7] = [
        "stair-down",
        "stair-up",
        "portal",
        "branch",
        "teleport",
        "teleport-up",
        "teleport-down",
    ];
    const TYPES2I: [LevelRegionType; 7] =
        [DownStair, UpStair, Portal, Branch, Tele, UpTele, DownTele];
    world.create_des_coder();
    lcheck_param_table(lua, &mut args)?;
    let mut lregion = l_get_lregion(lua, &args)?;
    lregion.rtype = TYPES2I[get_table_option(lua, &args, "type", Some("stair-down"), &TYPES)?];
    // C reads it, keeps it and never uses it
    get_table_int_opt(lua, &args, "padding", 0)?;
    lregion.rname = get_table_str_opt(lua, world, &args, "name", None)?;
    world.levregion_add(lregion);
    Ok(Vec::new())
}

/// C `lspo_exclusion(L)`: `des.exclusion`.
// C: sp_lev.c lspo_exclusion
pub fn lspo_exclusion(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    const TYPES: [&str; 4] = [
        "teleport",
        "teleport-up",
        "teleport-down",
        "monster-generation",
    ];
    const TYPES2I: [LevelRegionType; 4] = [Tele, UpTele, DownTele, MonGen];
    world.create_des_coder();
    lcheck_param_table(lua, &mut args)?;
    let zonetype = TYPES2I[get_table_option(lua, &args, "type", Some("teleport"), &TYPES)?];
    let given = get_table_region(lua, &args, "region", false)?;
    let [x1, y1, x2, y2] = given.unwrap_or([-1; 4]);
    let croom = world.coder_croom();
    let mut corner = |x, y| {
        let crd = sp_coord_pack(x, y);
        let (x, y) = world.get_location_coord(ANY_LOC | NO_LOC_WARN, croom, crd);
        (x as i16, y as i16)
    };
    let ((lx, ly), (hx, hy)) = (corner(x1, y1), corner(x2, y2));
    let zone = ExclusionZone {
        zonetype,
        lx,
        ly,
        hx,
        hy,
    };
    // C's chain has the newest first
    world.level.exclusion_zones.insert(0, zone);
    Ok(Vec::new())
}
