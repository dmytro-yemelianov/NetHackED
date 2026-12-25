//! The quest pager (C questpgr.c): the texts of `quest.lua`, read by a Lua state of their own,
//! and the arrival message of a special level; what the hero is told on the quest's levels
//! (quest.c `onquest`).

mod convert;
mod onquest;
#[cfg(test)]
mod tests;

use nethacked_lua::Value;
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::splev::lua::args::{get_table_option, get_table_str_opt};
use crate::splev::lua::{LoadError, State};
use crate::world::{say, SimulationWorld};

/// C `QTEXT_FILE`.
const QTEXT_FILE: &str = "quest.lua";

impl SimulationWorld {
    /// C `com_pager(msgid)`: a text for every role.
    // C: questpgr.c com_pager
    pub(crate) fn com_pager(&mut self, msgid: &str, events: &mut Vec<GameEvent>) {
        self.com_pager_core("common", msgid, None, events);
    }

    /// C `qt_pager(msgid)`: her role's text, else the one for every role.
    // C: questpgr.c qt_pager
    pub(crate) fn qt_pager(&mut self, msgid: &str, events: &mut Vec<GameEvent>) {
        // C `urole.filecode`: "Arc" of "Archeologist"
        let filecode: String = self.role_name().chars().take(3).collect();
        if !self.com_pager_core(&filecode, msgid, None, events) {
            self.com_pager(msgid, events);
        }
    }

    /// C `stinky_nemesis(mon)`: the words for the nemesis who died tell of noxious fumes.
    // C: questpgr.c stinky_nemesis
    fn stinky_nemesis(&mut self) -> bool {
        let filecode: String = self.role_name().chars().take(3).collect();
        let Some(mesg) = self.pager_text(&filecode, "killed_nemesis", None) else {
            return false;
        };
        let mesg = mesg.replace('\n', " ").to_lowercase();
        let bad = ["noxious", "poisonous", "toxic"];
        let after = bad.iter().find_map(|word| mesg.find(word));
        after.is_some_and(|i| mesg[i..].contains(" gas") || mesg[i..].contains(" fumes"))
    }

    /// C `nemesis_stinks(mx, my)`, when the nemesis is one who does: the cloud
    /// of gas is not the hero's, even if she killed it.
    // C: quest.c nemesis_stinks
    pub(crate) fn nemesis_stinks(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        if self.stinky_nemesis() {
            let save_mon_moving = std::mem::replace(&mut self.attack.mon_moving, true);
            self.create_gas_cloud(at, 5, 8, events);
            self.attack.mon_moving = save_mon_moving;
        }
    }

    /// C `com_pager_core(section, msgid, showerror, rawtext)`: a new state for every text, whose
    /// `nhlib.lua` draws, then the text `msgid` of `section` in `quest.lua`, or in the text
    /// `source` of a test. False when there is none.
    // not modelled: the window of a text of several lines or with an `output`, and its synopsis
    // for ^P (interface); the texts in Ukrainian (M8)
    // C: questpgr.c com_pager_core
    fn com_pager_core(
        &mut self,
        section: &str,
        msgid: &str,
        source: Option<&str>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let text = self.pager_text(section, msgid, source);
        if let Some(text) = &text {
            self.deliver_by_pline(text, events);
        }
        text.is_some()
    }

    /// The text of `com_pager_core`, not told (C `rawtext`).
    // C: questpgr.c com_pager_core
    fn pager_text(&mut self, section: &str, msgid: &str, source: Option<&str>) -> Option<String> {
        let mut lua = self.nhl_init().ok()?;
        let read = match source {
            Some(text) => {
                let run = lua.exec(self, QTEXT_FILE, text.as_bytes());
                run.map(drop).map_err(LoadError::from)
            }
            None => self.nhl_loadlua(&mut lua, QTEXT_FILE),
        };
        let text = match read {
            Ok(()) => self.quest_text(&mut lua, section, msgid).unwrap_or(None),
            Err(_) => None,
        };
        self.nhl_done(lua);
        text
    }

    /// `questtext[section][msgid]` of the state, or the text its `msg_fallbacks` names: its
    /// `text`, or one of the array's by `rn2(nelems) + 1`.
    // C: questpgr.c com_pager_core
    fn quest_text(
        &mut self,
        lua: &mut State,
        section: &str,
        msgid: &str,
    ) -> Result<Option<String>, LoadError> {
        let questtext = lua.global("questtext");
        let texts = lua.get(&questtext, &Value::str(section));
        let mut found = lua.get(&texts, &Value::str(msgid));
        if !matches!(found, Value::Table(_)) && matches!(texts, Value::Table(_)) {
            let fallbacks = lua.get(&questtext, &Value::str("msg_fallbacks"));
            if let Some(other) = get_table_str_opt(lua, self, &[fallbacks], msgid, None)? {
                found = lua.get(&texts, &Value::str(other));
            }
        }
        if !matches!(found, Value::Table(_)) {
            return Ok(None);
        }
        let entry = [found];
        let text = get_table_str_opt(lua, self, &entry, "text", None)?;
        let howtoput = ["pline", "window", "text", "menu", "default"];
        get_table_option(lua, &entry, "output", Some("default"), &howtoput)?;
        if text.is_some() {
            return Ok(text);
        }
        let nelems = lua.len(&entry[0]);
        if nelems < 2 {
            return Ok(None);
        }
        let n = i64::from(self.rn2(nelems as u32)) + 1;
        let line = lua.get(&entry[0], &Value::Int(n));
        Ok(Some(
            String::from_utf8_lossy(&lua.check_str(Some(&line), -1)?).into_owned(),
        ))
    }

    /// C `deliver_by_pline(str)`: each line of `text`, converted.
    // C: questpgr.c deliver_by_pline
    fn deliver_by_pline(&self, text: &str, events: &mut Vec<GameEvent>) {
        let mut rest = text;
        while !rest.is_empty() {
            let (line, next) = rest.split_once('\n').unwrap_or((rest, ""));
            let line = self.convert_line(line);
            if !line.is_empty() {
                say(events, &line); // C pline says nothing of an empty line
            }
            rest = next;
        }
    }

    /// C `deliver_splev_message()`: what the level's file had to say, once.
    // C: questpgr.c deliver_splev_message
    pub fn deliver_splev_message(&mut self, events: &mut Vec<GameEvent>) {
        if let Some(text) = self.lev_message.take() {
            self.deliver_by_pline(&text, events);
        }
    }
}
