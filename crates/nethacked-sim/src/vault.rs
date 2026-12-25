//! Vaults and their guards (vault.c): card V1. `guard` holds the functions
//! other lanes call, `arrive` the guard's coming, `walk` and `leave` his
//! walk out, `corridor` his fake corridor and the vault's walls.

mod arrive;
mod corridor;
mod guard;
mod leave;
pub(crate) mod query;
pub(crate) mod typ;
mod walk;

pub use arrive::GuardAsk;

use nethacked_arena::{ActorId, Egd};
use nethacked_i18n::monnam::noit_monnam_cap;
use nethacked_i18n::{GuardSays, Messages};
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `VAULT_GUARD_TIME` (hack.h:69): the turns in a vault before its guard
/// comes.
const VAULT_GUARD_TIME: i32 = 30;

impl SimulationWorld {
    /// C `EGD(grd)`: the guard's record.
    pub(crate) fn egd(&self, grd: ActorId) -> Option<&Egd> {
        self.arena.actors.get(grd)?.mon.egd.as_deref()
    }

    /// C `EGD(grd)`, to change.
    pub(crate) fn egd_mut(&mut self, grd: ActorId) -> Option<&mut Egd> {
        self.arena.actors.get_mut(grd)?.mon.egd.as_deref_mut()
    }

    /// C `um_dist(x, y, n)` (apply.c:692): `c` is more than `n` squares
    /// from the hero in either direction.
    // C: apply.c um_dist
    fn gd_um_dist(&self, c: Coord, n: i32) -> bool {
        let hero = self.hero_coord();
        (hero.x as i32 - c.x as i32).abs() > n || (hero.y as i32 - c.y as i32).abs() > n
    }

    /// C `levl[x][y].typ`; off the map, stone.
    fn typ_at(&self, x: i32, y: i32) -> i8 {
        let at = crate::monmove::isok(x, y);
        at.map_or(typ::STONE, |c| typ::typ_of(self.level.get_tile(c)).0)
    }

    /// C `SetVoice(grd, 0, 80, 0); verbalize(...)`: what the guard says.
    // not modelled: SetVoice, the voice of a line (M8)
    fn gd_say(&self, line: GuardSays, events: &mut Vec<GameEvent>) {
        say(events, &Messages::guard_says(line, self.locale));
    }

    /// C `noit_Monnam(grd)`.
    fn gd_name(&self, grd: ActorId) -> String {
        noit_monnam_cap(&self.monster_view(grd), self.locale)
    }
}
