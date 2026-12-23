//! The state of a dungeon's themed rooms, which C keeps for the whole game and the engine makes
//! again: its `align` is stored with the dungeon, and the shuffle of `nhlib.lua` draws only once.

use nethacked_lua::{Error, Value};

use super::{LoadError, State};
use crate::world::SimulationWorld;

/// `nh.rn2` while `nhlib.lua` runs in a state that C would have kept: no draw.
fn no_draw(_: &mut State, _: &mut SimulationWorld, _: Vec<Value>) -> Result<Vec<Value>, Error> {
    Ok(vec![Value::Int(0)])
}

/// The global `align` of a state: the alignments in the order they were shuffled.
fn align_of(lua: &State) -> Option<[String; 3]> {
    let align = lua.global("align");
    let word = |i| match lua.get(&align, &Value::Int(i)) {
        Value::Str(word) => Some(String::from_utf8_lossy(&word).into_owned()),
        _ => None,
    };
    Some([word(1)?, word(2)?, word(3)?])
}

impl SimulationWorld {
    /// `nhl_init` for the themes of dungeon `dnum`: the first one draws the order of `align` and
    /// stores it with the dungeon (`themes_align`); a later one takes the stored order and draws
    /// nothing. The caller runs the dungeon's file in the state, and ends it with `nhl_done`.
    // C: nhlua.c nhl_init
    pub fn nhl_init_themes(&mut self, dnum: usize) -> Result<State, LoadError> {
        let dungeon = self.dungeon.dungeons.get(dnum);
        let Some(stored) = dungeon.and_then(|dungeon| dungeon.themes_align.clone()) else {
            let lua = self.nhl_init()?;
            if let Some(dungeon) = self.dungeon.dungeons.get_mut(dnum) {
                dungeon.themes_align = align_of(&lua);
            }
            return Ok(lua);
        };
        let mut lua = self.new_state()?;
        let nh = lua.global("nh");
        let rn2 = lua.get(&nh, &Value::str("rn2"));
        lua.register(&nh, "rn2", no_draw);
        self.nhl_loadlua(&mut lua, "nhlib.lua")?;
        lua.set(&nh, Value::str("rn2"), rn2);
        let align = lua.new_table();
        for (i, word) in (1..).zip(stored) {
            lua.set(&align, Value::Int(i), Value::str(word));
        }
        lua.set_global("align", align);
        Ok(lua)
    }
}
