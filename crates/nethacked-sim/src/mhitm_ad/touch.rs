//! Handlers of G2: touches that change the defender (the `mdef == &gy.youmonst`
//! branch of C uhitm.c `mhitm_ad_heal`, a nurse's care).

use crate::mhitm_ad::MhitmData;
use nethacked_arena::{ActorId, ActorRecord};
use nethacked_data::{item_skill, RoleId};
use nethacked_i18n::Messages;
use nethacked_types::Attack;
use nethacked_types::ItemClass;

use crate::actions::equipment::resolve_item_def;
use crate::ad_effects::HeroAttackEffect;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `mhitm_ad_heal` on the hero: a nurse heals a hero who wields no
    /// weapon or weapon-tool and wears no armour (and may raise her maximum HP, then
    /// leave or flee); otherwise a Healer is asked to cooperate every fifth
    /// turn. A cancelled nurse, or one hitting a cockatrice-formed hero, is
    /// an ordinary hit. Curing sickness is not modelled (no Sick, M7).
    // C: uhitm.c mhitm_ad_heal
    pub(crate) fn nurse_heals(
        &mut self,
        nurse: &ActorRecord,
        nurse_id: ActorId,
        dmg: u32,
        events: &mut Vec<GameEvent>,
    ) -> HeroAttackEffect {
        let hit = |damage| HeroAttackEffect {
            damage,
            attacker_done: false,
        };
        if nurse.is_cancelled || self.hero_touch_petrifies() {
            return hit(dmg);
        }
        if !self.hero_bare_for_nurse() {
            if self.role_id != Some(RoleId::Healer) {
                return hit(dmg);
            }
            if self.scheduler.turn % 5 == 0 {
                say(events, Messages::doc_cooperate(self.locale));
            }
            return hit(0);
        }
        let who = self.mon_nam(nurse);
        say(events, &Messages::nurse_hits(&who, self.locale));
        let goaway = self.nurse_heal_hp();
        if self.rn2(3) == 0 {
            self.exercise(Attr::Str, true, events);
        }
        if self.rn2(3) == 0 {
            self.exercise(Attr::Con, true, events);
        }
        let done = goaway || self.rn2(33) == 0;
        if goaway {
            self.arena.actors.remove(nurse_id); // C mongone
        } else if done {
            self.rloc_unless_restricted(nurse_id, events);
            let _fleetim = self.d(3, 6); // C monflee(magr, d(3, 6), ...)
            if let Some(m) = self.arena.actors.get_mut(nurse_id) {
                m.is_fleeing = true;
            }
        }
        HeroAttackEffect {
            damage: 0,
            attacker_done: done,
        }
    }

    /// C `mhitm_ad_heal`'s healing: `rnd(7)` hit points; on `!rn2(7)` the
    /// maximum grows (unpolymorphed, while below `5 * ulevel + d(2 *
    /// ulevel, 10)`) and `!rn2(13)` sends the nurse away. Returns whether
    /// she goes.
    fn nurse_heal_hp(&mut self) -> bool {
        let polyd = self.hero.polymorph.is_some();
        let heal = self.rnd(7);
        let mut goaway = false;
        let mut raise = false;
        if self.rn2(7) == 0 {
            let level = self.arena.actors.get(self.player_id).map_or(1, |p| p.level);
            let max_hp = self
                .arena
                .actors
                .get(self.player_id)
                .map_or(0, |p| p.max_hp);
            raise = polyd || max_hp < 5 * level + self.d(2 * level, 10);
            goaway = self.rn2(13) == 0;
        }
        let Some(p) = self.arena.actors.get_mut(self.player_id) else {
            return goaway;
        };
        p.max_hp += u32::from(raise);
        p.hp = (p.hp + heal).min(p.max_hp);
        let (hp, max) = (p.hp as i32, p.max_hp as i32);
        match self.hero.polymorph.as_mut() {
            Some(form) => (form.hp, form.max_hp) = (hp, max), // C u.mh, u.mhmax
            None => (self.hero.base_hp, self.hero.base_max_hp) = (hp, max),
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

impl SimulationWorld {
    /// C `mhitm_ad_tlpt(magr, mattk, mdef, mhm)` (uhitm.c). Stub (G2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_tlpt
    pub fn mhitm_ad_tlpt(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_tlpt");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_curs(magr, mattk, mdef, mhm)` (uhitm.c). Stub (G2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_curs
    pub fn mhitm_ad_curs(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_curs");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_drin(magr, mattk, mdef, mhm)` (uhitm.c). Stub (G2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_drin
    pub fn mhitm_ad_drin(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_drin");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_poly(magr, mattk, mdef, mhm)` (uhitm.c). Stub (G2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_poly
    pub fn mhitm_ad_poly(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_poly");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_heal(magr, mattk, mdef, mhm)` (uhitm.c). Stub (G2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_heal
    pub fn mhitm_ad_heal(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_heal");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_halu(magr, mattk, mdef, mhm)` (uhitm.c). Stub (G2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_halu
    pub fn mhitm_ad_halu(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_halu");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_legs(magr, mattk, mdef, mhm)` (uhitm.c). Stub (G2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_legs
    pub fn mhitm_ad_legs(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_legs");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_famn(magr, mattk, mdef, mhm)` (uhitm.c). Stub (G2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_famn
    pub fn mhitm_ad_famn(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_famn");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_pest(magr, mattk, mdef, mhm)` (uhitm.c). Stub (G2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_pest
    pub fn mhitm_ad_pest(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_pest");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }

    /// C `mhitm_ad_dise(magr, mattk, mdef, mhm)` (uhitm.c). Stub (G2): today's `hero_ad_effect` for the hero.
    // C: uhitm.c mhitm_ad_dise
    pub fn mhitm_ad_dise(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mhitm_ad_dise");
        self.todays_handler(magr, mattk, mdef, mhm, events);
    }
}
