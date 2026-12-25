//! A monster's hit on the hero (C mhitu.c `hitmu`).

use nethacked_arena::ActorId;
use nethacked_data::mondata::hides_under;
use nethacked_data::RoleId;
use nethacked_i18n::{HiddenUnder, Messages};
use nethacked_types::Attack;

use crate::events::GameEvent;
use crate::mhitm_ad::MhitmData;
use crate::mon_types::MAttk;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `hitmu(mtmp, mattk)`: the attack hit; its damage, its type's
    /// effect, and what the hero's form does back.
    // C: mhitu.c hitmu
    pub fn hitmu(&mut self, mon: ActorId, mattk: &Attack, events: &mut Vec<GameEvent>) -> MAttk {
        let olduasmon = self.youmonst_data().and_then(|d| {
            self.ruleset
                .monsters
                .iter()
                .position(|m| std::ptr::eq(m, d))
        });
        let mut mhm = MhitmData {
            hitflags: MAttk::MISS,
            ..MhitmData::default()
        };
        if !self.canspotmon(&self.arena.actors[mon]) {
            self.map_invisible(self.arena.actors[mon].coord);
        }
        self.hitmu_unhides(mon, events);
        mhm.damage = self.d(u32::from(mattk.n), u32::from(mattk.d)) as i32;
        let undead = self.mdat(mon).is_some_and(|d| d.is_undead());
        if (undead || self.is_vampshifter(mon)) && self.midnight() {
            mhm.damage += self.d(u32::from(mattk.n), u32::from(mattk.d)) as i32;
        }
        let first = events.len();
        self.mhitm_adtyping(mon, mattk, self.player_id, &mut mhm, events);
        let wielding = self.arena.actors[mon].mon.mw.is_some();
        self.mhitm_knockback(
            mon,
            self.player_id,
            mattk,
            &mut mhm.hitflags,
            wielding,
            events,
        );
        if mhm.done {
            return mhm.hitflags;
        }
        self.hitmu_damage(mon, &mut mhm, events);
        // the engine's record of the blow, for its observers (no C line); it
        // tells what the blow's poison or fire took too
        let did = events.split_off(first);
        events.extend(
            did.into_iter()
                .filter(|e| !matches!(e, GameEvent::HeroHurt)),
        );
        events.push(GameEvent::AttackLanded {
            attacker: mon,
            target: self.player_id,
            damage: mhm.damage.max(0) as u32,
            lethal: self.ending.game.is_some(),
        });
        if self.ending.game.is_some() {
            return mhm.hitflags; // C mdamageu: done_in_by does not return
        }
        let res = if mhm.damage != 0 {
            self.passiveum(olduasmon, mon, mattk, events)
        } else {
            MAttk::HIT
        };
        self.attacked_hero(self.player_id, events); // stop_occupation
        res
    }

    /// C hitmu: the damage the hero takes, less for her negative armour
    /// class and her half physical damage.
    // C: mhitu.c hitmu
    fn hitmu_damage(&mut self, mon: ActorId, mhm: &mut MhitmData, events: &mut Vec<GameEvent>) {
        if self.arena.actors[self.player_id].hp < 1 {
            self.mdamageu(mon, 1, events);
            mhm.damage = 0;
        }
        // Negative armor class reduces damage done instead of fully
        // protecting against hits.
        let uac = self.arena.actors[self.player_id].ac;
        if mhm.damage != 0 && uac < 0 {
            mhm.damage -= self.rnd(uac.unsigned_abs()) as i32;
            mhm.damage = mhm.damage.max(1);
        }
        if mhm.damage > 0 {
            // Mitre of Holiness, even if not currently blessed
            let mitre = self.role_is(RoleId::Priest)
                && (self.worn.uarmh).is_some_and(|h| self.is_quest_artifact(h))
                && self.mon_hates_blessings(mon);
            if self.half_physical_damage() || mitre {
                mhm.damage = (mhm.damage + 1) / 2;
            }
            if mhm.permdmg {
                self.hitmu_permdmg(mhm.damage);
            }
            self.mdamageu(mon, mhm.damage, events);
        }
    }

    /// C hitmu: a monster hidden under an object, or an eel, that hits the
    /// hero shows itself.
    fn hitmu_unhides(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let rec = &self.arena.actors[mon];
        let hider = self
            .mdat(mon)
            .is_some_and(|d| hides_under(d) || d.glyph == ';'); // S_EEL
        if !rec.mon.mundetected || !hider {
            return;
        }
        self.arena.actors[mon].mon.mundetected = false;
        let rec = &self.arena.actors[mon];
        if self.tp_sensemon(rec) || self.detect_monsters() {
            return;
        }
        let at = rec.coord;
        let Some(obj) = self.arena.items_at_floor(at).first().copied() else {
            return; // not modelled: newsym (display)
        };
        let what = if self.blind() && !self.arena.items[obj].obj.dknown {
            None
        } else if self.is_pool(at) {
            // not modelled: Underwater, which names the object (M7)
            Some(None)
        } else {
            Some(Some(self.doname_drawn(obj)))
        };
        let what = match &what {
            None => HiddenUnder::Something,
            Some(None) => HiddenUnder::Water,
            Some(Some(o)) => HiddenUnder::Obj(o),
        };
        // Amonnam that reads "It" is "Something"
        let view = self.monster_view(mon);
        let named = self.canspotmon(&self.arena.actors[mon]);
        let who = named.then_some(&view);
        say(events, &Messages::hidden_under(who, what, self.locale));
    }

    /// C hitmu: Death's touch takes some of the damage off the hero's
    /// maximum hit points, never below one a level.
    fn hitmu_permdmg(&mut self, damage: i32) {
        let upolyd = self.hero.upolyd();
        let ulevel = self.hero_level() as i32;
        let p = &self.arena.actors[self.player_id];
        let uhpmax = if upolyd {
            self.hero.base_max_hp
        } else {
            p.max_hp as i32
        };
        let mut permdmg = self.rn2((damage / 2 + 1) as u32) as i32;
        if upolyd || uhpmax > 25 * ulevel {
            permdmg = damage;
        } else if uhpmax > 10 * ulevel {
            permdmg += damage / 2;
        } else if uhpmax > 5 * ulevel {
            permdmg += damage / 4;
        }
        let lowerlimit = if upolyd {
            (self.youmonst_data().map_or(0, |d| d.level) as i32).min(ulevel)
        } else {
            ulevel.max(1) // minuhpmax(1)
        };
        // u.mhmax when polymorphed, else u.uhpmax: the actor's maximum
        let p = &mut self.arena.actors[self.player_id];
        let hpmax = p.max_hp as i32;
        if hpmax - permdmg > lowerlimit {
            p.max_hp = (hpmax - permdmg) as u32;
        } else if hpmax > lowerlimit {
            p.max_hp = lowerlimit as u32;
        }
        Self::sync_hero_form_from_actor(&mut self.hero, p);
    }
}
