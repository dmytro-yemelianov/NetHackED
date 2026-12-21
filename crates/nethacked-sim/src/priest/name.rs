//! What the temple's code asks of a priest (card T1): his name (C do_name.c
//! `x_monnam`'s branch of priests and minions), his worth (makemon.c
//! `set_malign` of a priest) and the floor of a room (C `struct mkroom`).

use nethacked_arena::{ActorId, ActorRecord};
use nethacked_i18n::monnam::{self, Article};

use crate::world::SimulationWorld;

/// C `struct mkroom`'s `lx`, `hx`, `ly`, `hy`: the floor of a room, inside
/// its walls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RoomBox {
    pub lx: i32,
    pub hx: i32,
    pub ly: i32,
    pub hy: i32,
}

/// C `upstart(s)`: the first letter in capitals.
pub(crate) fn upstart(s: String) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => s,
    }
}

impl SimulationWorld {
    /// C `mon_nam(mon)`, or `Monnam(mon)` with `cap`, of a priest or a
    /// minion: `x_monnam`'s own branch for them (do_name.c:886-903), "the
    /// priest of Odin". Any other monster, one in a disguise, and one the
    /// hero does not spot ("it") by the common name.
    // C: do_name.c x_monnam
    pub(crate) fn priest_monnam(&self, mon: &ActorRecord, cap: bool) -> String {
        let view = self.view_of_record(mon);
        let known = view.spotted || view.steed || view.engulfer || view.game_over;
        let holy = mon.mon.ispriest || mon.mon.isminion;
        if !(known && holy && view.disguise.is_none()) {
            return match cap {
                true => monnam::monnam_cap(&view, self.locale),
                false => monnam::mon_nam(&view, self.locale),
            };
        }
        // do_hallu and do_invis: mon_nam suppresses neither
        let name = self.priestname(mon, Article::The, false, self.hallucination());
        if cap {
            upstart(name)
        } else {
            name
        }
    }

    /// C `set_malign(mon)` of a priest, whose shrine's god counts (EPRI
    /// `shralign`), or of any other monster.
    // C: makemon.c set_malign
    pub(crate) fn set_malign_priest(&mut self, mon: ActorId) {
        let m = &self.arena.actors[mon].mon;
        match m.epri.as_ref().filter(|_| m.ispriest).map(|e| e.shralign) {
            Some(own) => self.set_malign_as(mon, Some(own)),
            None => self.set_malign(mon),
        }
    }

    /// C `svr.rooms[idx]`'s floor (`lx`..`hx`, `ly`..`hy`).
    pub(crate) fn room_box(&self, idx: usize) -> Option<RoomBox> {
        let r = &self.svr_room(idx)?.rect;
        Some(RoomBox {
            lx: r.x1 as i32 + 1,
            hx: r.x2 as i32 - 1,
            ly: r.y1 as i32 + 1,
            hy: r.y2 as i32 - 1,
        })
    }
}
