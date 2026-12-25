//! A monster comes upon the hero who hides or poses as an object (C mhitu.c
//! `mattacku`, before the to-hit).

use nethacked_arena::{ActorId, MApType};
use nethacked_data::mondata::{is_hider, likes_gold};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, WornMask};
use nethacked_i18n::{HeroFound, Messages};

use super::getmattk::UVars;
use crate::events::GameEvent;
use crate::mdeath::sticks;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// Whether the attack of `mon` only finds the hero out: a hider, a mimic,
    /// or one who mimics after she ate a mimic's corpse.
    // C: part of mhitu.c mattacku
    pub(super) fn finds_out_hero(
        &mut self,
        mon: ActorId,
        v: UVars,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if v.range2 || !v.foundyou || self.plight.uswallow {
            return false;
        }
        let posing = self.u_ap_type();
        let hidden = self.plight.uundetected;
        if !hidden && posing == MApType::Nothing {
            return false;
        }
        let mimic = self.youmonst_data().is_some_and(|d| d.glyph == 'm'); // S_MIMIC
        if !hidden && !mimic && posing != MApType::Object {
            return false;
        }
        if !self.canspotmon(&self.arena.actors[mon]) {
            self.map_invisible(self.arena.actors[mon].coord);
        }
        if hidden {
            self.plight.uundetected = false;
            let ceiling_hider = self
                .youmonst_data()
                .is_some_and(|d| is_hider(d) && d.id != Some(M::TRAPPER));
            if ceiling_hider {
                self.falls_from_ceiling(mon, events);
            } else {
                self.surface_hider_found(mon, v.youseeit, events);
            }
        } else if mimic {
            self.mimic_found(mon, v.youseeit, events);
        } else {
            self.posed_object_found(mon, v.youseeit, events);
        }
        true
    }

    /// "Wait, newt!  ...", with the hero's form and name.
    fn wait_there_is(&self, mon: ActorId, what: HeroFound, events: &mut Vec<GameEvent>) {
        let form = self.youmonst_data().map_or("", |d| self.form_name(d));
        let plname = &self.arena.actors[self.player_id].name;
        let view = self.monster_view(mon);
        let line = Messages::wait_there_is(&view, what, (form, plname), self.locale);
        say(events, &line);
    }

    /// The ceiling hider falls: `mon` takes her place, and she lands beside
    /// it, or on its head when she is a piercer.
    // C: part of mhitu.c mattacku
    fn falls_from_ceiling(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let Some(form) = self.youmonst_data().cloned() else {
            return;
        };
        let (here, there) = (self.hero_coord(), self.arena.actors[mon].coord);
        let ceiling = self.ceiling(here);
        say(events, &Messages::you_fall_from_the(ceiling, self.locale));
        // off the map (C remove_monster): her own square is no place for her,
        // so there it leaves its old one free
        self.place_monster(mon, here);
        let cc = self.enexto(here, &form);
        // a fish won't voluntarily swap positions when it's in water and hero
        // is over land
        let fish = self.mdat(mon).is_some_and(|d| d.glyph == ';')
            && self.is_pool(there)
            && !self.is_pool(here);
        let Some(mut cc) = cc.filter(|_| !fish) else {
            self.place_monster(mon, there); // put back
            let view = self.monster_view(mon);
            say(
                events,
                &Messages::draws_back_as_you_drop(&view, self.locale),
            );
            return;
        };
        if self.arena.actors[mon].mon.wormno != 0 {
            self.worm_move(mon);
            // tail hasn't grown, so if it now occupies <cc.x,.y> then one of
            // its original spots must be free
            if self.m_at(cc).is_some() {
                cc = self.enexto(here, &form).unwrap_or(cc);
            }
        }
        self.teleds_drag(cc, events); // move hero
        self.set_apparxy(mon);
        if form.glyph == 'p' {
            self.piercer_lands_on(mon, events); // lurkers don't attack
        }
    }

    // C: part of mhitu.c mattacku
    fn piercer_lands_on(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let helmet = self.which_armor(mon, WornMask::W_ARMH);
        if let Some(obj) = helmet.filter(|o| self.hard_helmet(*o)) {
            let (view, helm) = (self.monster_view(mon), self.helm_simple_name(obj));
            say(
                events,
                &Messages::your_blow_glances_off(&view, helm, self.locale),
            );
            return;
        }
        let hit = 3 + self.find_mac(mon) <= self.rnd(20) as i32;
        let view = self.monster_view(mon);
        say(
            events,
            &Messages::hit_by_falling_you(&view, hit, self.locale),
        );
        if hit {
            let dmg = self.d(3, 6);
            self.power_hurts(mon, dmg, events);
        }
    }

    // C: part of mhitu.c mattacku
    fn surface_hider_found(&mut self, mon: ActorId, seen: bool, events: &mut Vec<GameEvent>) {
        if !seen {
            say(events, Messages::tries_to_move_where_you_hide(self.locale));
            return;
        }
        let here = self.hero_coord();
        let form = self.youmonst_data().map(|d| (d.id, d.glyph));
        let trapper = form.is_some_and(|(id, _)| id == Some(M::TRAPPER));
        let eel = form.is_some_and(|(_, glyph)| glyph == ';');
        let obj = self.arena.items_at_floor(here).first().copied();
        if trapper || (eel && (obj.is_some() || self.is_pool(here))) {
            self.wait_there_is(mon, HeroFound::Hidden, events);
        } else if let Some(obj) = obj {
            // The message is phrased so as to be directed at the monster, not
            // the player, which makes "laid by you" wrong.
            let save_spe = self.arena.items[obj].enchantment;
            if self.otyp(obj) == Some(K::EGG) {
                self.arena.items[obj].enchantment = 0;
            }
            let what = self.doname(obj);
            self.arena.items[obj].enchantment = save_spe;
            self.wait_there_is(mon, HeroFound::Under(&what), events);
        }
    }

    /// The hero might be a mimic, concealed via `#monster`.
    // C: part of mhitu.c mattacku
    fn mimic_found(&mut self, mon: ActorId, seen: bool, events: &mut Vec<GameEvent>) {
        let sticky = self.youmonst_data().is_some_and(sticks);
        if sticky && !seen {
            say(events, Messages::it_gets_stuck_on_you(self.locale));
        } else {
            self.wait_there_is(mon, HeroFound::Mimic, events);
        }
        if sticky {
            self.set_ustuck(Some(mon));
        }
        self.hero_stops_posing();
    }

    /// A non-mimic hero might be mimicking an object after eating a mimic's
    /// corpse; she stops at once.
    // C: part of mhitu.c mattacku
    fn posed_object_found(&mut self, mon: ActorId, seen: bool, events: &mut Vec<GameEvent>) {
        if seen {
            let what = self.hero_mimic_obj_name();
            self.wait_there_is(mon, HeroFound::Posed(&what), events);
        } else {
            let gold =
                self.mdat(mon).is_some_and(likes_gold) && self.hero_poses_as(Some(K::GOLD_PIECE));
            say(events, Messages::something_disturbs_you(gold, self.locale));
        }
        if self.hero_helpless() {
            // this should always be the case
            let form = self.youmonst_data().filter(|_| self.hero.upolyd());
            let form = form.map(|d| self.form_name(d));
            let line = Messages::you_appear_again(form, self.locale);
            self.unmul(&line, events);
        }
    }
}
