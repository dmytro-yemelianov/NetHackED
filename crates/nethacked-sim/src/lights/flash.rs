//! A flash of light hits a monster (C uhitm.c `flash_hits_mon`).

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_data::mondata::haseyes;
use nethacked_data::monsters::pmname;
use nethacked_data::symbols::MAP_SYMS;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_i18n::monnam::{a_monnam, monnam_cap, y_monnam};
use nethacked_i18n::{t_explain, t_monster, Messages};

use crate::events::GameEvent;
use crate::monnam::mgender;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `flash_hits_mon(mtmp, otmp)`: the flash of `otmp`, which comes from
    /// the hero, shows a disguised monster, wakes a sleeping one or blinds it.
    /// 1 if that had an effect she noticed.
    // not modelled: display_nhwindow, the pause after the message in the dark (M8)
    // C: uhitm.c flash_hits_mon
    pub(crate) fn flash_hits_mon(
        &mut self,
        mtmp: ActorId,
        otmp: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if self.attack.notonhead {
            return 0;
        }
        let loc = self.locale;
        let useeit = self.canseemon(&self.arena.actors[mtmp]);
        let mut res = self.flash_unmasks(mtmp, events);
        let eyes = self.mdat(mtmp).is_some_and(haseyes);
        if self.arena.actors[mtmp].mon.msleeping && eyes {
            self.arena.actors[mtmp].mon.msleeping = false;
            if useeit {
                let who = self.mon_nam(&self.arena.actors[mtmp]);
                say(events, &Messages::flash_awakens(&who, loc));
                res = true;
            }
        } else if self.mdat(mtmp).is_some_and(|d| d.glyph == 'y') {
            // S_LIGHT
        } else if !(self.resists_blnd_mon(mtmp) || self.resists_blnd_by_arti(mtmp)) {
            if useeit {
                let who = monnam_cap(&self.monster_view(mtmp), loc);
                say(events, &Messages::flash_blinds_it(&who, loc));
                res = true;
            }
            self.flash_blinds(mtmp, otmp, events);
        } else if useeit {
            // not modelled: shieldeff (M8)
            let view = self.monster_view(mtmp);
            let lit = self.level.lit_at(self.arena.actors[mtmp].coord);
            say(events, &Messages::flash_shines(&view, lit, loc));
        }
        i32::from(res)
    }

    /// `flash_hits_mon` of a monster that plays something: it wakes, and shows
    /// itself. Whether the hero saw that.
    // C: part of `flash_hits_mon` (uhitm.c)
    fn flash_unmasks(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let m = &self.arena.actors[mtmp];
        if m.mon.m_ap_type == MApType::Nothing {
            return false;
        }
        let (at, loc) = (m.coord, self.locale);
        let old = self.glyph_at(at);
        let what = self.flashed_disguise(mtmp);
        self.wakeup(mtmp, false, events); // also ends quickmimic
        if self.glyph_at(at) == old {
            return false;
        }
        let (view, tame) = (self.monster_view(mtmp), self.arena.actors[mtmp].is_tame);
        let who = match tame {
            true => y_monnam(&view, loc),
            false => a_monnam(&view, loc),
        };
        say(events, &Messages::flash_reveals(&what, &who, tame, loc));
        true
    }

    /// `mhidden_description(mtmp, MHID_ALTMON, whatbuf)` of a monster that
    /// plays something: without an article.
    // C: part of `mhidden_description` (pager.c)
    fn flashed_disguise(&mut self, mtmp: ActorId) -> String {
        let m = &self.arena.actors[mtmp];
        let (at, look) = (m.coord, m.mon.mappearance);
        match m.mon.m_ap_type {
            MApType::Furniture => t_explain(MAP_SYMS[look as usize].explain, self.locale),
            MApType::Object if self.remembered_object(at).is_some() => self.mimic_object(mtmp).0,
            MApType::Object => Messages::something(self.locale).into(),
            _ => t_monster(pmname(M(look as u16), mgender(m)), self.locale),
        }
    }

    /// `flash_hits_mon` of a monster that does not resist: the light hurts a
    /// gremlin, and any other may flee; close by it is blind for good.
    // C: part of `flash_hits_mon` (uhitm.c)
    fn flash_blinds(&mut self, mtmp: ActorId, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let m = &self.arena.actors[mtmp];
        // obj->ox, obj->oy are the hero's
        let tmp = dist2(self.hero_coord(), m.coord);
        let hp = m.hp;
        if self.mdat(mtmp).is_some_and(|d| d.id == Some(M::GREMLIN)) {
            // Rule #1: Keep them out of the light.
            let amt = if self.otyp(otmp) == Some(K::WAN_LIGHT) {
                let dice = 1 + i32::from(self.arena.items[otmp].enchantment);
                self.d(dice.max(0) as u32, 4) as i32
            } else {
                self.rnd(hp.min(4)) as i32
            };
            self.light_hits_gremlin(mtmp, amt, events);
        }
        if self.deadmonster(mtmp) {
            return;
        }
        if !self.attack.mon_moving {
            self.setmangry(mtmp, true, events);
        }
        if tmp < 9 && !self.arena.actors[mtmp].mon.isshk && self.rn2(4) != 0 {
            let fleetime = match self.rn2(4) {
                0 => 0,
                _ => self.rnd(100) as i32,
            };
            self.monflee(mtmp, fleetime, false, true, events);
        }
        let mblinded = if tmp < 3 {
            0
        } else {
            self.rnd(1 + 50 / tmp as u32)
        };
        if let Some(m) = self.arena.actors.get_mut(mtmp) {
            m.mon.mcansee = false;
            m.mon.mblinded = mblinded as _;
        }
    }
}
