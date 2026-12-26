//! Hiding (V2; C mon.c `restrap`, `hideunder`, `maybe_unhide_at`,
//! `hide_monst`).

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_data::mondata::{ceiling_hider, hides_under, is_hider, touch_petrifies};
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Tile, TrapType};

use crate::attack_state::PlnMsg;
use crate::events::GameEvent;
use crate::monmove::gait::gait;
use crate::props::effects::dist2;
use crate::world::SimulationWorld;

/// C `is_pit(ttyp)` (trap.h): a pit or a spiked pit.
pub(crate) fn is_pit(t: TrapType) -> bool {
    matches!(t, TrapType::Pit | TrapType::SpikedPit)
}

impl SimulationWorld {
    /// C `restrap(mtmp)` (mon.c:4662): a hider the hero does not watch may
    /// hide again, by `rn2(3)`; a mimic takes a shape, the others hide on
    /// the floor of a room. True when it did.
    // C: mon.c restrap
    pub fn restrap(&mut self, mon: ActorId) -> bool {
        let seen = self.cansee(self.arena.actors[mon].coord);
        self.restrap_seen(mon, seen)
    }

    /// `restrap` with `seen`, C's `cansee(mtmp->mx, mtmp->my)`.
    // C: mon.c restrap
    fn restrap_seen(&mut self, mon: ActorId, seen: bool) -> bool {
        let m = &self.arena.actors[mon];
        if m.is_cancelled || m.mon.m_ap_type != MApType::Nothing || seen || self.rn2(3) != 0 {
            return false;
        }
        let m = &self.arena.actors[mon];
        let trapped = m.mon.mtrapped && self.trap_at(m.coord).is_some_and(|t| !is_pit(t));
        let next2u = dist2(m.coord, self.hero_coord()) < 3;
        // can't hide on ceiling if there isn't one
        let no_ceiling = self.mdat(mon).is_some_and(ceiling_hider) && !self.has_ceiling();
        if self.plight.ustuck == Some(mon) || trapped || no_ceiling || (self.sensemon(m) && next2u)
        {
            return false;
        }
        let mimic = self.mdat(mon).is_some_and(|d| d.glyph == 'm');
        if mimic {
            if m.mon.msleeping || m.mon.mfrozen != 0 {
                return false;
            }
            self.set_mimic_sym(mon);
            return true;
        }
        if *self.level.get_tile(m.coord) == Tile::Room {
            self.arena.actors[mon].mon.mundetected = true;
            return true;
        }
        false
    }

    /// C `maybe_unhide_at(x, y)` (mon.c:4698): a hider at `c` shows itself
    /// when nothing it can hide under lies there any more, or it is trapped,
    /// and an eel out of water.
    // C: mon.c maybe_unhide_at
    pub fn maybe_unhide_at(&mut self, c: Coord, events: &mut Vec<GameEvent>) {
        let found = self.mon_at(c);
        let Some(mon) = found.or_else(|| (c == self.hero_coord()).then_some(self.player_id)) else {
            return;
        };
        let (undetected, trapped) = match mon == self.player_id {
            true => (self.plight.uundetected, self.plight.utrap != 0),
            false => {
                let m = &self.arena.actors[mon].mon;
                (m.mundetected, m.mtrapped)
            }
        };
        if !undetected {
            return;
        }
        let mdat = match mon == self.player_id {
            true => self.youmonst_data(),
            false => self.mdat(mon),
        };
        let top = self.arena.items_at_floor(c).first().copied();
        let under = mdat.is_some_and(hides_under)
            && (top.is_none() || trapped || !top.is_some_and(|o| self.can_hide_under_obj(o)));
        let eel = mdat.is_some_and(|d| d.glyph == ';') && !self.level.get_tile(c).is_pool();
        if under || eel {
            self.hideunder(mon, events);
        }
    }

    /// `if (u_at(x, y) && u.uundetected && hides_under(gy.youmonst.data))
    /// (void) hideunder(&gy.youmonst);`: what she hid under may be gone.
    // C: part of dig.c rot_corpse, explode.c scatter, invent.c useupf
    pub(crate) fn hidden_hero_at(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        if at == self.hero_coord() && self.plight.uundetected {
            self.hides_under_what_is_left(events);
        }
    }

    /// `if (hides_under(gy.youmonst.data)) (void) hideunder(&gy.youmonst);`
    // C: part of pickup.c pickup
    pub(crate) fn hides_under_what_is_left(&mut self, events: &mut Vec<GameEvent>) {
        if self.youmonst_data().is_some_and(hides_under) {
            self.hideunder(self.player_id, events);
        }
    }

    /// C `hideunder(mtmp)` (mon.c:4726): `mon` hides under an object or in
    /// the water. True when it did. "You see" comes when the hero sees it.
    // C: mon.c hideunder
    pub fn hideunder(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        if mon == self.player_id {
            return self.hero_hideunder();
        }
        let seeit = !self.in_mklev && self.canseemon(&self.arena.actors[mon]);
        self.hideunder_seen(mon, seeit, events)
    }

    /// `hideunder(&gy.youmonst)`: her form hides, or cannot any more; #monster
    /// has its own line for it.
    // C: part of mon.c hideunder
    fn hero_hideunder(&mut self) -> bool {
        let (at, you) = (self.hero_coord(), self.player_id);
        let trapped = self.plight.utrap != 0 || self.trap_at(at).is_some_and(|t| !is_pit(t));
        let undetected = if trapped {
            false
        } else if self.youmonst_data().is_some_and(|d| d.glyph == ';') {
            self.is_pool(at)
                && !self.is_waterlevel()
                && (!self.plight.uinwater || !self.couldsee(at))
        } else {
            let top = self.hiding_place(you, at);
            top.is_some_and(|obj| self.under_more_than_cockatrices(you, obj))
        };
        self.plight.uundetected = undetected;
        undetected
    }

    /// `hideunder` with `seeit`, whether the hero sees `mon`.
    // C: mon.c hideunder
    pub(super) fn hideunder_seen(
        &mut self,
        mon: ActorId,
        seeit: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let at = self.arena.actors[mon].coord;
        let mdat = self.mdat(mon).cloned();
        let eel = mdat.as_ref().is_some_and(|d| d.glyph == ';');
        let trapped =
            self.arena.actors[mon].mon.mtrapped || self.trap_at(at).is_some_and(|t| !is_pit(t));
        let mut seenobj = None;
        let undetected = if self.plight.ustuck == Some(mon) || trapped {
            false
        } else if eel {
            seenobj = Some(Messages::the_water(self.locale).to_string());
            self.is_pool(at)
                && !self.is_waterlevel()
                && (!self.plight.uinwater || !self.couldsee(at))
        } else if let Some(obj) = self.hiding_place(mon, at) {
            seenobj = Some(self.ansimpleoname(obj));
            self.under_more_than_cockatrices(mon, obj)
        } else {
            false
        };
        // C names it before it hides (`seenmon = y_monnam(mtmp)`, mon.c:4784)
        let who =
            seeit.then(|| nethacked_i18n::monnam::y_monnam(&self.monster_view(mon), self.locale));
        let m = &mut self.arena.actors[mon];
        m.mon.mundetected = undetected;
        if let (true, Some(who)) = (undetected, who) {
            let locomo = match (eel, mdat) {
                (true, _) => Messages::dives(self.locale).to_string(),
                (false, Some(d)) => Messages::locomotion(gait(&d), "hide", self.locale),
                (false, None) => "hide".to_string(),
            };
            let what = seenobj.unwrap_or_default();
            let line = Messages::you_see_hide(&who, &locomo, &what, self.locale);
            self.say_flagged(events, &line, PlnMsg::HideUnder); // C mon.c:4794-4796
            self.attack.last_hider = self.arena.actors[mon].mon.m_id;
        }
        undetected
    }

    /// The top object of `at` that `mon` can hide under: one that hides,
    /// not for a pet under a cursed one, and not in water or lava.
    // C: mon.c hideunder
    fn hiding_place(&self, mon: ActorId, at: Coord) -> Option<ItemId> {
        let obj = *self.arena.items_at_floor(at).first()?;
        let tile = self.level.get_tile(at);
        let mdat = match mon == self.player_id {
            true => self.youmonst_data(),
            false => self.mdat(mon),
        };
        let hides = mdat.is_some_and(hides_under);
        let pet = self.arena.actors[mon].tameness > 0;
        (hides
            && self.can_hide_under_obj(obj)
            && (!pet || !self.cursed_object_at(at))
            && !tile.is_pool()
            && !tile.is_lava())
        .then_some(obj)
    }

    /// Most monsters will not hide under a cockatrice corpse, but under a
    /// pile with more than that.
    // C: mon.c hideunder
    fn under_more_than_cockatrices(&self, mon: ActorId, top: ItemId) -> bool {
        let resists = match mon == self.player_id {
            true => self.h_or_e(Prop::StoneRes),
            false => self.resists_elem(mon, Prop::StoneRes),
        };
        if resists {
            return true;
        }
        let at = self.arena.actors[mon].coord;
        let pile = self.arena.items_at_floor(at);
        let mut from_top = pile.into_iter().skip_while(|o| *o != top);
        let petrifies = |o: ItemId| {
            self.otyp(o) == Some(K::CORPSE)
                && self
                    .corpse_def(&self.arena.items[o])
                    .is_some_and(touch_petrifies)
        };
        from_top.any(|o| !petrifies(o))
    }

    /// C `hide_monst(mon)` (mon.c:4806): when the hero comes back to a level,
    /// a hider may hide before its next move, with its square out of her
    /// sight for that; a mimic tries twice.
    // C: mon.c hide_monst
    pub fn hide_monst(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let Some(mdat) = self.mdat(mon).cloned() else {
            return;
        };
        let hider_under = hides_under(&mdat) || mdat.glyph == ';';
        let m = &self.arena.actors[mon];
        if !(is_hider(&mdat) || hider_under)
            || m.mon.mundetected
            || m.mon.m_ap_type != MApType::Nothing
        {
            return;
        }
        if is_hider(&mdat) {
            self.restrap_seen(mon, false);
        }
        if mdat.glyph == 'm' && self.arena.actors[mon].mon.m_ap_type == MApType::Nothing {
            self.restrap_seen(mon, false);
        }
        if hider_under {
            self.hideunder_seen(mon, false, events);
        }
    }
}
