//! C uhitm.c `mhitm_ad_heal`: a nurse's care.

use nethacked_arena::ActorId;
use nethacked_data::{item_skill, RoleId};
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::Messages;
use nethacked_types::{Attack, ItemClass};

use crate::actions::equipment::resolve_item_def;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::mhitm_ad::MhitmData;
use crate::mon_types::MAttk;
use crate::mtravel::RLOC_MSG;
use crate::world::{say, SimulationWorld};

/// C `SICK_ALL` (you.h:401).
const SICK_ALL: i32 = 0x03;

impl SimulationWorld {
    /// C `mhitm_ad_heal(magr, mattk, mdef, mhm)`: a nurse heals a hero who
    /// wields no weapon or weapon-tool and wears no armour (and may raise
    /// her maximum HP, cure her sickness, then leave or flee); otherwise a
    /// Healer is asked to cooperate every fifth turn. A cancelled nurse, or
    /// one hitting a cockatrice-formed hero, and every other defender take
    /// a physical hit.
    // C: uhitm.c mhitm_ad_heal
    pub fn mhitm_ad_heal(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if mdef != self.player_id {
            // uhitm and mhitm
            self.mhitm_ad_phys(magr, mattk, mdef, mhm, events);
            return; // C: `if (mhm->done) return;` and nothing after
        }
        // mhitu: a cancelled nurse is just an ordinary monster, nurses
        // don't heal those that cause petrification
        let polyd = self.hero.polymorph.is_some();
        // C Upolyd && touch_petrifies(pd), D2's helper (mhitm_ad/body.rs)
        if self.arena.actors[magr].is_cancelled || self.hero_touch_petrifies() {
            self.handler_hitmsg(magr, mattk, events);
            return;
        }
        // weapon check should match the one in sounds.c for MS_NURSE
        if !self.hero_bare_for_nurse() {
            self.nurse_not_bare(magr, mattk, mhm, events);
            return;
        }
        // not modelled: pline_mon's highlight of magr (M8)
        let who = monnam_cap(&self.monster_view(magr), self.locale);
        say(events, &Messages::nurse_hits(&who, self.locale));
        let goaway = self.nurse_heal_hp(polyd);
        if self.rn2(3) == 0 {
            self.exercise(Attr::Str, true, events);
        }
        if self.rn2(3) == 0 {
            self.exercise(Attr::Con, true, events);
        }
        // C Sick
        if self.uprop(nethacked_data::Prop::Sick).intrinsic != 0 {
            self.make_sick(0, None, false, SICK_ALL, events);
        }
        if goaway {
            self.mongone(magr, events);
            (mhm.done, mhm.hitflags) = (true, MAttk::DEF_DIED); // return 2???
            return;
        } else if self.rn2(33) == 0 {
            if !self.tele_restrict(magr, events) {
                self.rloc(magr, RLOC_MSG, events);
            }
            let fleetime = self.d(3, 6) as i32;
            self.monflee(magr, fleetime, true, false, events);
            (mhm.done, mhm.hitflags) = (true, MAttk::HIT | MAttk::DEF_DIED); // return 3???
            return;
        }
        mhm.damage = 0;
    }

    /// uhitm.c:4369-4378: a hero with a weapon or armor: a Healer is asked
    /// to cooperate every fifth turn (no damage), anyone else is hit.
    fn nurse_not_bare(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if self.role_id == Some(RoleId::Healer) {
            if !self.deaf() && self.scheduler.turn % 5 == 0 {
                // not modelled: SetVoice(magr, 0, 80, 0), a voice (M8)
                say(events, Messages::doc_cooperate(self.locale));
            }
            mhm.damage = 0;
        } else {
            self.handler_hitmsg(magr, mattk, events);
        }
    }

    /// uhitm.c:4320-4344: `rnd(7)` hit points; on `!rn2(7)` the maximum
    /// grows (unpolymorphed, while below `5 * ulevel + d(2 * ulevel, 10)`,
    /// raising the peak) and `!rn2(13)` sends the nurse away. Returns
    /// whether she goes.
    fn nurse_heal_hp(&mut self, polyd: bool) -> bool {
        let heal = self.rnd(7);
        let mut goaway = false;
        let mut raise = false;
        if self.rn2(7) == 0 {
            let p = &self.arena.actors[self.player_id];
            let (level, max_hp) = (p.level, p.max_hp);
            // no upper limit when polymorphed; effect is temporary
            raise = polyd || max_hp < 5 * level + self.d(2 * level, 10);
            goaway = self.rn2(13) == 0;
        }
        let p = &mut self.arena.actors[self.player_id];
        p.hp += heal;
        p.max_hp += u32::from(raise);
        p.hp = p.hp.min(p.max_hp);
        let max = p.max_hp as i32;
        Self::sync_hero_form_from_actor(&mut self.hero, p);
        if raise && !polyd && max > self.plight.uhppeak {
            self.plight.uhppeak = max;
        }
        goaway
    }

    /// C's nurse check: no weapon or weapon-tool (C `is_weptool`: a tool
    /// with an `oc_skill`, such as a pick-axe or a unicorn horn) wielded,
    /// no armour worn.
    // C: uhitm.c mhitm_ad_heal
    fn hero_bare_for_nurse(&self) -> bool {
        let weapon = self.uwep().and_then(|id| self.arena.items.get(id));
        let armed = weapon.is_some_and(|w| match w.class {
            ItemClass::Weapon => true,
            ItemClass::Tool => resolve_item_def(w, &self.ruleset)
                .and_then(|def| def.id)
                .and_then(item_skill)
                .is_some(),
            _ => false,
        });
        !armed && self.worn.armor().next().is_none()
    }
}
