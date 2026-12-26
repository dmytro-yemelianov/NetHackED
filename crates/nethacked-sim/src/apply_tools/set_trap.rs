//! A land mine or a bear trap that is set over many turns (C apply.c
//! `use_trap`, `set_trap`).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::mondata::{digests, nohands};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{CantSetTrap, Messages, TrapWork};
use nethacked_types::{Buc, Skill, SkillLevel, Tile, TrapType};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::memory::trapname;
use crate::mtrap::mintrapflags::FORCEBUNGLE;
use crate::occupation::Occupation;
use crate::question::ItemsAsk;
use crate::throw::closed_door;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// She is busy with no trap any more.
    // C: apply.c reset_trapset
    pub(crate) fn reset_trapset(&mut self) {
        self.marks.trapinfo.tobj = None;
        self.marks.trapinfo.force_bungle = false;
    }

    /// The trap that `otmp` becomes.
    fn trap_of(&self, otmp: ItemId) -> TrapType {
        match self.otyp(otmp) {
            Some(K::LAND_MINE) => TrapType::Landmine,
            _ => TrapType::BearTrap,
        }
    }

    /// Why no trap can be set where she is.
    // C: part of `use_trap` (apply.c)
    fn cant_set_trap(&self) -> Option<CantSetTrap> {
        use CantSetTrap as C;
        let u = self.hero_coord();
        let tile = self.level.get_tile(u);
        Some(if self.youmonst_data().is_some_and(nohands) {
            C::WithoutHands
        } else if self.stunned() {
            C::Stunned
        } else if self.plight.uswallow {
            let ptr = self.plight.ustuck.and_then(|m| self.mdat(m));
            match ptr.is_some_and(digests) {
                true => C::Swallowed,
                false => C::Engulfed,
            }
        } else if self.plight.uinwater {
            C::Underwater
        } else if self.levitation() {
            C::Levitating
        } else if self.is_pool(u) {
            C::InWater
        } else if tile.is_lava() {
            C::InLava
        } else if let Some(stway) = self.stairway_at(u) {
            match stway.isladder {
                true => C::OnLadder,
                false => C::OnStairs,
            }
        } else if tile.is_furniture()
            || tile.is_obstructed()
            || closed_door(tile)
            || self.trap_at(u).is_some()
        {
            C::Here
        } else if self.is_airlevel() || self.is_waterlevel() {
            match tile {
                Tile::Air => C::Midair,
                Tile::Cloud => C::InCloud,
                _ => C::InThisPlace, // Air/Water Plane catch-all
            }
        } else {
            return None;
        })
    }

    /// Applying a land mine or a bear trap: she begins to set it, or goes on
    /// where she stopped. A poor rider is asked first.
    // C: apply.c use_trap
    pub(crate) fn use_trap(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        if let Some(why) = self.cant_set_trap() {
            say(events, &Messages::cant_set_trap(why, loc));
            return self.reset_trapset();
        }
        let ttyp = self.trap_of(otmp);
        let u = self.hero_coord();
        let (ux, uy) = (u.x as i32, u.y as i32);
        let info = self.marks.trapinfo;
        if info.tobj == Some(otmp) && (info.tx, info.ty) == (ux, uy) {
            return self.work_on_trap(TrapWork::Resume, otmp, events);
        }
        let blind = self.blind();
        let mut time_needed = match self.acurr(Attr::Dex) {
            18.. => 2,
            13.. => 3,
            8.. => 4,
            _ => 5,
        };
        if blind {
            time_needed *= 2;
        }
        if ttyp == TrapType::BearTrap {
            time_needed += match self.acurr(Attr::Str) {
                18.. => 0,
                13.. => 1,
                8.. => 2,
                _ => 4,
            };
        }
        let info = &mut self.marks.trapinfo;
        (info.tobj, info.tx, info.ty) = (Some(otmp), ux, uy);
        info.time_needed = time_needed;
        let riding = self.hero.skills.level(Skill::Riding);
        if let Some(steed) = self.usteed().filter(|_| riding < SkillLevel::Basic) {
            let least = if self.sets_clumsily(otmp) { 3 } else { 5 };
            let chance = i32::from(self.rnl(10) > least);
            let view = self.monster_view(steed);
            say(events, &Messages::poor_reach_from(&view, loc));
            let prompt = Messages::continue_attempt(trapname(ttyp), loc);
            let ask = ItemsAsk::TrapContinue { trap: otmp, chance };
            return self.ask_items(ask, prompt, Vec::new());
        }
        self.begin_trap(otmp, events);
    }

    /// `Fumbling || otmp->cursed`.
    fn sets_clumsily(&self, otmp: ItemId) -> bool {
        self.h_or_e(nethacked_data::Prop::Fumbling) || self.arena.items[otmp].buc == Buc::Cursed
    }

    /// The answer to "Continue your attempt to set the bear trap?"; `chance`:
    /// she bungles it.
    // C: apply.c use_trap
    pub(crate) fn trap_continued(
        &mut self,
        otmp: ItemId,
        chance: i32,
        yes: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let ttyp = self.trap_of(otmp);
        if !yes {
            self.reset_trapset();
        } else if chance != 0 && ttyp == TrapType::BearTrap {
            // drop it without arming it
            self.reset_trapset();
            let line = Messages::you_drop_the_trap(trapname(ttyp), self.locale);
            say(events, &line);
            self.dropx(otmp, events);
        } else {
            if chance != 0 {
                // set it off
                self.marks.trapinfo.time_needed = 0;
                self.marks.trapinfo.force_bungle = true;
            }
            self.begin_trap(otmp, events);
        }
        self.applied(otmp, true, events);
    }

    // C: part of `use_trap` (apply.c)
    fn begin_trap(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        self.work_on_trap(TrapWork::Begin, otmp, events);
        self.use_unpaid_trapobj(otmp, self.hero_coord(), events);
    }

    // C: part of `use_trap` (apply.c)
    fn work_on_trap(&mut self, work: TrapWork, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let whose = self.shk_your(otmp);
        let trap = trapname(self.trap_of(otmp));
        say(
            events,
            &Messages::sets_trap(work, &whose, trap, self.locale),
        );
        self.moveloop.occupation = Some(Occupation::SettingTrap);
    }

    /// One turn of setting the trap; true while she is still busy.
    // C: apply.c set_trap
    pub(crate) fn set_trap(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let info = self.marks.trapinfo;
        let u = self.hero_coord();
        let mine = |o: &ItemId| {
            let item = self.arena.items.get(*o);
            item.is_some_and(|i| i.location == ItemLocation::CarriedBy(self.player_id))
        };
        let here = (info.tx, info.ty) == (u.x as i32, u.y as i32);
        let Some(otmp) = info.tobj.filter(mine).filter(|_| here) else {
            // trap object might have been stolen or hero teleported
            self.reset_trapset();
            return false;
        };
        self.marks.trapinfo.time_needed -= 1;
        if self.marks.trapinfo.time_needed > 0 {
            return true; // still busy
        }
        let ttyp = self.trap_of(otmp);
        if self.maketrap(u, ttyp, events) {
            if let Some(trap) = self.level.traps.get_mut(&u) {
                trap.madeby_u = true;
            }
            self.feeltrap(u);
            self.add_shop_damage(u, 0); // schedule removal
            if !info.force_bungle {
                let line = Messages::you_finish_arming(trapname(ttyp), self.locale);
                say(events, &line);
            }
            let slips = self.sets_clumsily(otmp) && self.rnl(10) > 5;
            if slips || info.force_bungle {
                let flags = if info.force_bungle { FORCEBUNGLE } else { 0 };
                self.dotrap(u, flags, events);
            }
        } else {
            // this shouldn't happen
            say(events, Messages::trap_setting_fails(self.locale));
        }
        self.useup(otmp);
        self.reset_trapset();
        false
    }
}
