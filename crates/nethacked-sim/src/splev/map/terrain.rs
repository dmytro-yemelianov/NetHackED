//! C `sp_lev.c`: the terrain of a square or a selection (`des.terrain`,
//! `des.replace_terrain`), and what a flood of a selection asks of a square.

use nethacked_lua::{Error, Lua, Value};
use nethacked_types::{Tile, COLNO, ROWNO};

use super::MapFragment;
use crate::monmove::isok;
use crate::splev::lua::args::{
    field, get_table_int_opt, get_table_mapchr, get_table_mapchr_opt, get_table_str,
    lcheck_param_table, nhl_error,
};
use crate::splev::lua::coord::{get_coord, get_table_region, get_table_xy_or_coord, sp_coord_pack};
use crate::splev::lua::location::{square, ANY_LOC};
use crate::splev::lua::mapchr::{
    check_mapchr, tile_of_typ, INVALID_TYPE, MATCH_WALL, MAX_TYPE, STONE,
};
use crate::splev::selection::lua::l_selection_check;
use crate::splev::selection::Selection;
use crate::terrain::SetLit;
use crate::world::{NhRect, SimulationWorld};

/// C `SET_LIT_NOCHANGE` (rm.h).
const SET_LIT_NOCHANGE: i32 = -2;

impl SimulationWorld {
    /// C's numbers of `levl[x][y].typ`.
    // C: sp_lev.c match_maptyps
    pub fn match_maptyps(&self, typ: i16, levltyp: i16) -> bool {
        // C's IS_STWALL
        let stwall = tile_of_typ(levltyp as i8).is_some_and(|t| t.is_stwall());
        !(typ == i16::from(MATCH_WALL) && !stwall || typ < i16::from(MAX_TYPE) && typ != levltyp)
    }

    /// C's `levl[x][y].typ`; stone off the level.
    pub(super) fn levl_typ(&self, x: i32, y: i32) -> i8 {
        square(x, y).map_or(STONE, |c| self.level.get_tile(c).typ() as i8)
    }

    // C: sp_lev.c floodfillchk_match_under
    fn floodfillchk_match_under(&self, x: i32, y: i32) -> bool {
        let typ = self.making.as_ref().map(|m| m.floodfill_under_typ);
        typ == Some(self.levl_typ(x, y).into())
    }

    // C: sp_lev.c set_floodfillchk_match_under
    pub fn set_floodfillchk_match_under(&mut self, typ: i16) {
        self.making_mut().floodfill_under_typ = typ;
        self.set_selection_floodfillchk(Self::floodfillchk_match_under);
    }

    // C: sp_lev.c floodfillchk_match_accessible
    pub fn floodfillchk_match_accessible(&self, x: i32, y: i32) -> bool {
        square(x, y).is_some_and(|c| {
            let tile = self.level.get_tile(c);
            tile.accessible() || matches!(tile, Tile::SecretDoor { .. } | Tile::SecretCorr)
        })
    }

    /// `ter` and `tlit` are C's `terrain`.
    // C: sp_lev.c sel_set_ter
    pub(super) fn sel_set_ter(&mut self, x: i32, y: i32, ter: i8, tlit: i32) {
        // C's set_levltyp refuses what is no square and what is no type of one
        let (Some(c), Some(tile)) = (isok(x, y), tile_of_typ(ter)) else {
            return;
        };
        if !self.set_levltyp_lit(c, tile, SetLit::of(tlit)) {
            return;
        }
        let horizontal = match self.level.get_tile(c) {
            // a secret door is a closed one in the engine without its mask
            Tile::SecretDoor { .. } | Tile::Door { .. } => square(x - 1, y)
                .is_some_and(|w| self.level.get_tile(w).is_wall() || self.level.sq(w).horizontal),
            Tile::IronBars => true,
            tile if tile.typ() == 2 => true, // HWALL
            Tile::Ice { .. } => {
                let making = self.making_mut();
                if making.splev_init_present {
                    let was_moat = !making.icedpools;
                    self.level.set_tile(c, Tile::Ice { was_moat });
                }
                false
            }
            Tile::Cloud => {
                // clouds cannot have engravings
                self.level.remove_engraving(c);
                false
            }
            _ => false,
        };
        if horizontal {
            self.level.sq.entry(c).or_default().horizontal = true;
        }
    }

    /// `arg` is the `typ` to set.
    // C: sp_lev.c sel_set_feature
    pub fn sel_set_feature(&mut self, x: i32, y: i32, arg: i16) {
        let Some(c) = isok(x, y) else {
            return;
        };
        if self.level.get_tile(c).is_furniture() {
            return;
        }
        if let Some(tile) = tile_of_typ(arg as i8) {
            self.level.set_tile(c, tile);
        }
    }

    // C: sp_lev.c sel_set_lit
    pub(super) fn sel_set_lit(&mut self, x: i32, y: i32, lit: bool) {
        if let Some(c) = square(x, y) {
            let lava = self.level.get_tile(c).is_lava();
            self.level.set_lit(c, lava || lit);
        }
    }

    /// The selection of the rectangle, whose corners are those of the file.
    // C: sp_lev.c lspo_replace_terrain
    fn selection_of_region(&mut self, [x1, y1, x2, y2]: [i32; 4]) -> Selection {
        let croom = self.coder_croom();
        let (rx1, ry1) = self.get_location((x1, y1), ANY_LOC, croom);
        let (rx2, ry2) = self.get_location((x2, y2), ANY_LOC, croom);
        let mut sel = Selection::selection_new();
        for x in rx1.max(0)..=rx2.min(COLNO as i32 - 1) {
            for y in ry1.max(0)..=ry2.min(ROWNO as i32 - 1) {
                sel.selection_setpoint(x, y, 1);
            }
        }
        sel
    }
}

/// What `des.terrain` changes.
enum Place {
    At(i32, i32),
    Sel(Selection),
}

/// The fields `x` and `y` or `coord` of the table, else its `selection`.
// C: sp_lev.c lspo_terrain
fn place_of_table(lua: &mut Lua<SimulationWorld>, args: &[Value]) -> Result<Place, Error> {
    match get_table_xy_or_coord(lua, args)? {
        (-1, -1) => {
            let sel = field(lua, args, "selection");
            l_selection_check(lua, &[sel], 1).map(|sel| Place::Sel(sel.clone()))
        }
        (x, y) => Ok(Place::At(x as i32, y as i32)),
    }
}

/// The place, C's `typ` and the light that the arguments give.
// C: sp_lev.c lspo_terrain
fn terrain_args(
    lua: &mut Lua<SimulationWorld>,
    args: &mut Vec<Value>,
) -> Result<(Place, i8, i32), Error> {
    if args.len() == 1 {
        lcheck_param_table(lua, args)?;
        let place = place_of_table(lua, args)?;
        let ter = get_table_mapchr(lua, args, "typ")?;
        let tlit = get_table_int_opt(lua, args, "lit", SET_LIT_NOCHANGE)?;
        return Ok((place, ter, tlit));
    }
    let mapchr = |lua: &Lua<SimulationWorld>, n: usize| {
        let text = lua.check_str(args.get(n - 1), n as i32)?;
        Ok::<i8, Error>(check_mapchr(&String::from_utf8_lossy(&text)))
    };
    let (place, ter) = match args.as_slice() {
        [at @ Value::Table(_), Value::Str(_)] => {
            let ter = mapchr(lua, 2)?;
            let (x, y) = get_coord(lua, at)?.unwrap_or((0, 0));
            (Place::At(x as i32, y as i32), ter)
        }
        [_, _] => {
            let sel = l_selection_check(lua, args, 1)?.clone();
            (Place::Sel(sel), mapchr(lua, 2)?)
        }
        [x, y, _] => {
            let x = lua.check_int(Some(x), 1)? as i32;
            let y = lua.check_int(Some(y), 2)? as i32;
            (Place::At(x, y), mapchr(lua, 3)?)
        }
        _ => return Err(nhl_error(lua, "wrong parameters")),
    };
    Ok((place, ter, SET_LIT_NOCHANGE))
}

/// C `lspo_terrain(L)`: `des.terrain`.
// C: sp_lev.c lspo_terrain
pub fn lspo_terrain(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.create_des_coder();
    let (place, ter, tlit) = terrain_args(lua, &mut args)?;
    if ter == INVALID_TYPE {
        return Err(nhl_error(lua, "Erroneous map char"));
    }
    match place {
        Place::Sel(sel) => {
            sel.selection_iterate(&mut |x, y| world.sel_set_ter(x, y, ter, tlit));
        }
        Place::At(x, y) => {
            let crd = sp_coord_pack(x.into(), y.into());
            let (x, y) = world.get_location_coord(ANY_LOC, world.coder_croom(), crd);
            if isok(x, y).is_none() {
                return Err(nhl_error(lua, "terrain coord not ok"));
            }
            world.sel_set_ter(x, y, ter, tlit);
        }
    }
    Ok(Vec::new())
}

/// What `des.replace_terrain` looks for.
enum From {
    Typ(i8),
    Piece(MapFragment),
}

impl From {
    // C: sp_lev.c lspo_replace_terrain
    fn of(
        lua: &mut Lua<SimulationWorld>,
        world: &mut SimulationWorld,
        args: &[Value],
    ) -> Result<From, Error> {
        let fromtyp = get_table_mapchr_opt(lua, world, args, "fromterrain", INVALID_TYPE)?;
        if fromtyp != INVALID_TYPE {
            return Ok(From::Typ(fromtyp));
        }
        let mf = MapFragment::mapfrag_fromstr(&get_table_str(lua, args, "mapfragment")?);
        match (MapFragment::mapfrag_error(mf.as_ref()), mf) {
            (None, Some(mf)) => Ok(From::Piece(mf)),
            (error, _) => Err(nhl_error(lua, error.unwrap_or_default())),
        }
    }

    fn is_at(&self, world: &SimulationWorld, x: i32, y: i32) -> bool {
        match self {
            From::Piece(mf) => mf.mapfrag_match(world, x, y),
            From::Typ(typ) => {
                let levltyp = world.levl_typ(x, y);
                levltyp == *typ
                    || (*typ == MATCH_WALL
                        && world.match_maptyps(MATCH_WALL.into(), levltyp.into()))
            }
        }
    }
}

/// The squares `des.replace_terrain` looks at: a rectangle, a selection or the whole level.
// C: sp_lev.c lspo_replace_terrain
fn squares_to_replace(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    args: &[Value],
) -> Result<Selection, Error> {
    const NO_CORNERS: [i32; 4] = [-1; 4];
    let mut region = NO_CORNERS;
    for (value, name) in region.iter_mut().zip(["x1", "y1", "x2", "y2"]) {
        *value = get_table_int_opt(lua, args, name, -1)?;
    }
    if region == NO_CORNERS {
        if let Some(given) = get_table_region(lua, args, "region", true)? {
            region = given.map(|v| v as i32);
        }
    }
    if region != NO_CORNERS {
        return Ok(world.selection_of_region(region));
    }
    let sel = field(lua, args, "selection");
    if !sel.is_nil() {
        return Ok(l_selection_check(lua, &[sel], 1)?.clone());
    }
    let mut sel = Selection::selection_new();
    sel.selection_clear(1);
    Ok(sel)
}

/// C `lspo_replace_terrain(L)`: `des.replace_terrain`.
// C: sp_lev.c lspo_replace_terrain
pub fn lspo_replace_terrain(
    lua: &mut Lua<SimulationWorld>,
    world: &mut SimulationWorld,
    mut args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    world.create_des_coder();
    lcheck_param_table(lua, &mut args)?;
    let totyp = get_table_mapchr(lua, &args, "toterrain")?;
    let Some(to) = tile_of_typ(totyp) else {
        return Ok(Vec::new());
    };
    let from = From::of(lua, world, &args)?;
    let chance = get_table_int_opt(lua, &args, "chance", 100)?;
    let tolit = get_table_int_opt(lua, &args, "lit", SET_LIT_NOCHANGE)?;
    let mut sel = squares_to_replace(lua, world, &args)?;
    let mut rect = NhRect::default();
    sel.selection_getbounds(&mut rect);
    let rows = i32::from(rect.ly)..=i32::from(rect.hy);
    let columns = i32::from(rect.lx).max(1)..=i32::from(rect.hx);
    for (x, y) in columns.flat_map(|x| rows.clone().map(move |y| (x, y))) {
        if sel.selection_getpoint(x, y) != 0
            && from.is_at(world, x, y)
            && (world.rn2(100) as i32) < chance
        {
            if let Some(c) = isok(x, y) {
                world.set_levltyp_lit(c, to.clone(), SetLit::of(tolit));
            }
        }
    }
    Ok(Vec::new())
}
