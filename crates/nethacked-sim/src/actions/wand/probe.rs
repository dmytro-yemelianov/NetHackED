//! What a wand of probing shows: zap.c `probe_monster`, invent.c
//! `display_cinventory`.

use nethacked_arena::{ActorId, ItemId};
use nethacked_i18n::monnam::noit_monnam_cap;
use nethacked_i18n::objnam::{self, ObjView};
use nethacked_i18n::Messages;
use nethacked_types::Locale;

use crate::events::GameEvent;
use crate::invent::SortLoot;
use crate::world::{say, SimulationWorld};

/// C `QBUFSZ` (global.h).
const QBUFSZ: usize = 128;

/// C `cinv_doname(obj)`: `doname` with "trapped" before the state of the lock
/// (`trapped` is C `obj->otrapped`).
// C: invent.c cinv_doname
fn cinv_doname(obj: &ObjView, trapped: bool, locale: Locale) -> String {
    let name = objnam::doname(obj, locale);
    if !trapped || locale != Locale::En || name.len() + "trapped ".len() >= QBUFSZ {
        return name;
    }
    let (locked, unlocked) = (name.find(" locked"), name.find(" unlocked"));
    let name = match (locked, unlocked) {
        (Some(p), q) if q.is_none_or(|q| p < q) => name.replacen(" locked ", " trapped locked ", 1),
        (_, Some(_)) => name.replacen(" unlocked ", " trapped unlocked ", 1),
        _ => name,
    };
    name.replacen("an trapped ", "a trapped ", 1)
}

impl SimulationWorld {
    /// C `probe_monster(mtmp)`: how it is and what it carries.
    // not modelled: display_minventory's window (M8)
    // C: zap.c probe_monster
    pub(crate) fn probe_monster(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let at = self.attack.bhitpos.unwrap_or(self.arena.actors[mtmp].coord);
        self.mstatusline(mtmp, at, events);
        if self.attack.notonhead {
            return; // don't show minvent for long worm tail
        }
        let minvent = self.minvent(mtmp);
        if minvent.is_empty() {
            let who = noit_monnam_cap(&self.monster_view(mtmp), self.locale);
            let line = Messages::is_not_carrying(&who, self.engulfing_u(mtmp), self.locale);
            say(events, &line);
        }
        self.probe_objchain(&minvent);
    }

    /// C `display_cinventory(obj)`: what is in the container, its window as
    /// lines.
    // C: invent.c display_cinventory, invdisp_nothing, cinv_ansimpleoname
    pub(crate) fn display_cinventory(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let trapped = self.arena.items[obj].trapped;
        let (prefix, suffix, last_r) = Messages::contents_of_box(loc);
        let name = |v: &ObjView, l| cinv_doname(v, trapped, l);
        let simple = |v: &ObjView, l| objnam::ansimpleoname(v, l);
        let title = self.safe_qbuf_observe(prefix, suffix, obj, &name, Some(&simple), last_r);
        say(events, &title);
        let inside = self.arena.items_in_container(obj);
        if inside.is_empty() {
            say(events, Messages::contents_empty(loc));
        }
        for item in self.sortloot(&inside, SortLoot::Loot) {
            let name = self.doname_observe(item);
            say(events, &name);
        }
        self.arena.items[obj].obj.cknown = true;
    }
}
