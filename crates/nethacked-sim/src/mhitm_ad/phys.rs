//! The physical damage of a hit (C uhitm.c `mhitm_ad_phys`), for its three
//! branches: the hero's blow, a monster's blow on the hero (a hug, a weapon,
//! or a bare blow) and a monster's blow on a monster.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::items::Material;
use nethacked_data::mondata::{thick_skinned, touch_petrifies};
use nethacked_data::monsters::MonsterSpeciesId as Pm;
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_i18n::grammar::s_suffix;
use nethacked_i18n::monnam::{mon_nam_too, monnam_cap};
use nethacked_i18n::{Locale, Messages};
use nethacked_types::{Attack, AttackType as At};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::mdeath::sticks;
use crate::mhitm_ad::MhitmData;
use crate::mon_types::MAttk;
use crate::monmove::resist::hates_silver;
use crate::weapon::WeaponObj;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `mhitm_ad_phys(magr, mattk, mdef, mhm)`: the physical damage of
    /// a hit.
    // C: uhitm.c mhitm_ad_phys
    pub fn mhitm_ad_phys(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr == self.player_id {
            self.phys_uhitm(mattk, mdef, mhm);
        } else if mdef == self.player_id {
            self.phys_mhitu(magr, mattk, mhm, events);
        } else {
            self.phys_mhitm(magr, mattk, mdef, mhm, events);
        }
    }

    /// C mhitm_ad_phys, the hero's blow.
    fn phys_uhitm(&mut self, mattk: &Attack, mdef: ActorId, mhm: &mut MhitmData) {
        let pd = self.mdat(mdef);
        if pd.is_some_and(|d| d.id == Some(Pm::SHADE)) {
            mhm.damage = 0; // impossible("bad shade attack function flow?") without specialdmg
        }
        mhm.damage += mhm.specialdmg;
        if mattk.at == At::Weapon {
            // hmonas() uses known_hitum() to deal physical damage
            mhm.damage = 0;
        } else if matches!(mattk.at, At::Kick | At::Claw | At::Touch | At::Hug) {
            if pd.is_some_and(thick_skinned) {
                mhm.damage = if mattk.at == At::Kick {
                    0
                } else {
                    (mhm.damage + 1) / 2
                };
            }
            let udaminc = self.progress.udaminc;
            if udaminc > 0 {
                mhm.damage += udaminc;
            } else if mhm.damage > 0 {
                // ring(s) might be negative
                mhm.damage = (mhm.damage + udaminc).max(1);
            }
        }
    }

    /// C mhitm_ad_phys, a monster's blow on the hero.
    fn phys_mhitu(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if mattk.at == At::Hug && !self.youmonst_data().is_some_and(sticks) {
            self.phys_hug(magr, mattk, mhm, events);
            return;
        }
        // hand to hand weapon
        match self.arena.actors[magr].mon.mw {
            Some(otmp) if mattk.at == At::Weapon => {
                self.phys_weapon_on_hero(magr, mattk, otmp, mhm, events)
            }
            _ => {
                if mattk.at != At::Touch || mhm.damage != 0 || self.plight.ustuck != Some(magr) {
                    self.hitmsg(magr, mattk, None, events);
                    mhm.hitflags = mhm.hitflags | MAttk::HIT;
                }
            }
        }
    }

    /// C mhitm_ad_phys: a hug takes hold of the hero, or squeezes her.
    fn phys_hug(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if self.plight.ustuck.is_none() && self.rn2(2) != 0 {
            if self.u_slip_free(magr, mattk, events) {
                mhm.damage = 0; // hitflags |= M_ATTK_MISS
            } else {
                self.set_ustuck(Some(magr));
                say(
                    events,
                    &Messages::grabs_you(&self.monster_view(magr), self.locale),
                );
                mhm.hitflags = mhm.hitflags | MAttk::HIT;
            }
        } else if self.plight.ustuck == Some(magr) {
            self.exercise(Attr::Str, false, events);
            let rope = self
                .mdat(magr)
                .is_some_and(|d| d.id == Some(Pm::ROPE_GOLEM));
            say(events, Messages::being_squeezed(rope, self.locale));
        }
    }

    /// C mhitm_ad_phys: the weapon in a monster's hand hits the hero.
    fn phys_weapon_on_hero(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        otmp: ItemId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if let Some(species) = self.petrifying_corpse(otmp) {
            mhm.damage = 1;
            let line =
                Messages::hits_you_with_corpse(&self.monster_view(magr), &species, self.locale);
            say(events, &line);
            if self.uprop(Prop::Stoned).intrinsic == 0 && self.do_stone_u(magr, events) != 0 {
                mhm.hitflags = MAttk::HIT;
                mhm.done = true;
                return;
            }
        }
        let Some(obj) = self.weapon_obj(otmp) else {
            return;
        };
        let target = self.hero_target();
        mhm.damage += self.dmgval(&obj, &target);
        mhm.damage += self.gop_bonus(magr);
        mhm.damage = mhm.damage.max(1);
        let (you, dieroll) = (self.player_id, self.attack.mhitu_dieroll);
        let told = obj.artifact.is_some()
            && self.artifact_hit(Some(magr), you, otmp, &mut mhm.damage, dieroll, events);
        if !told {
            self.hitmsg(magr, mattk, None, events);
            mhm.hitflags = mhm.hitflags | MAttk::HIT;
        }
        if mhm.damage == 0 {
            return;
        }
        self.phys_weapon_wounds(magr, otmp, &obj, mhm, events);
        self.phys_weapon_poisons(magr, mattk, otmp, events);
    }

    /// C mhitm_ad_phys: a poisoned weapon (`was_poisoned`) poisons the hero
    /// on a to-hit roll of 5 or less, as poisoned ammo does (fatal 10).
    // C: uhitm.c mhitm_ad_phys
    fn phys_weapon_poisons(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        otmp: ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        let was_poisoned = self.arena.items[otmp].poisoned || self.permapoisoned(otmp);
        if !was_poisoned || self.attack.mhitu_dieroll > 5 {
            return;
        }
        let view = self.monster_view(magr);
        let monnam = monnam_cap(&view, Locale::En);
        let subj = self.mon_poisons_subj(magr, mattk);
        let buf = format!("{} {subj}", s_suffix(&monnam));
        // the same line as attrib.c:334's of `buf`, in the hero's language
        let told = Messages::mon_attack_poisoned(&view, subj, self.locale);
        self.poisoned(
            (&buf, &told),
            (crate::progress::A_STR, &view.name),
            (10, false),
            events,
        );
    }

    /// C mhitm_ad_phys: what the weapon's blow does to the hero beyond its
    /// damage: silver sears her, iron splits a pudding, the weapon erodes.
    fn phys_weapon_wounds(
        &mut self,
        magr: ActorId,
        otmp: ItemId,
        obj: &WeaponObj,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let hate_silver =
            self.plight.ulycn.is_some() || self.youmonst_data().is_some_and(hates_silver);
        if obj.material == Material::Silver && hate_silver {
            say(events, Messages::silver_sears_flesh(self.locale));
            self.exercise(Attr::Con, false, events);
        }
        // you take the damage _before_ being cloned; at least 2 hp to split
        let mut tmp = mhm.damage;
        let uac = self.arena.actors[self.player_id].ac;
        if uac < 0 {
            tmp -= self.rnd(uac.unsigned_abs()) as i32;
        }
        tmp = tmp.max(1);
        if self.half_physical_damage() {
            tmp = (tmp + 1) / 2;
        }
        // u.mh is 0 for a hero in her own form
        let upolyd = self.hero.upolyd();
        let umh = if upolyd {
            self.arena.actors[self.player_id].hp as i32
        } else {
            0
        };
        let form = self.youmonst_data().and_then(|d| d.id);
        let pudding = matches!(form, Some(Pm::BLACK_PUDDING | Pm::BROWN_PUDDING));
        if umh - tmp > 1 && matches!(obj.material, Material::Iron | Material::Metal) && pudding {
            if tmp > 1 {
                self.exercise(Attr::Str, false, events);
            }
            let p = &mut self.arena.actors[self.player_id];
            p.hp -= tmp as u32;
            Self::sync_hero_form_from_actor(&mut self.hero, p);
            mhm.damage = 0; // don't inflict more damage below
            if self.cloneu(events).is_some() {
                say(
                    events,
                    &Messages::you_divide(&self.monster_view(magr), self.locale),
                );
            }
        }
        self.rustm(self.player_id, otmp, events);
    }

    /// C mhitm_ad_phys, a monster's blow on a monster.
    fn phys_mhitm(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let mwep = self.arena.actors[magr]
            .mon
            .mw
            .filter(|_| matches!(mattk.at, At::Weapon | At::Claw));
        let both = [magr, mdef].map(|m| self.canseemon(&self.arena.actors[m]));
        if self.shade_miss((magr, mdef), mwep, false, both == [true; 2], events) {
            mhm.damage = 0;
            return;
        }
        let (pa, pd) = (self.mdat(magr).and_then(|d| d.id), self.mdat(mdef));
        if mattk.at == At::Kick && pd.is_some_and(thick_skinned) {
            mhm.damage = 0;
        } else if let Some(w) = mwep {
            self.phys_mhitm_weapon(magr, mattk, mdef, w, mhm, events);
        } else if pa == Some(Pm::PURPLE_WORM) && pd.is_some_and(|d| d.id == Some(Pm::SHRIEKER)) {
            // keep the shrieker alive for the engulf that follows
            let mhp = self.arena.actors[mdef].hp as i32;
            if mhm.damage >= mhp && mhp > 1 {
                mhm.damage = mhp - 1;
            }
        }
    }

    /// C mhitm_ad_phys: a monster's weapon hits a monster.
    fn phys_mhitm_weapon(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mwep: ItemId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if self.petrifying_corpse(mwep).is_some() {
            self.do_stone_mon(magr, mattk, mdef, mhm, events);
            if mhm.done {
                return;
            }
        }
        let Some(obj) = self.weapon_obj(mwep) else {
            return;
        };
        let target = self.weapon_target(mdef);
        mhm.damage += self.dmgval(&obj, &target);
        mhm.damage += self.gop_bonus(magr);
        mhm.damage = mhm.damage.max(1);
        if obj.artifact.is_some() {
            // the attack's own message if the artifact gave none
            let dieroll = mhm.dieroll;
            let told = self.artifact_hit(Some(magr), mdef, mwep, &mut mhm.damage, dieroll, events);
            if !told {
                if self.attack.vis {
                    let whom = mon_nam_too(&self.monster_view(mdef), mdef == magr, self.locale);
                    let who = self.monster_view(magr);
                    say(events, &Messages::mon_hits_mon(&who, &whom, self.locale));
                }
                mhm.hitflags = mhm.hitflags | MAttk::HIT;
            }
            if self.deadmonster(mdef) {
                let grew = self.grow_up(magr, Some(mdef), events).is_some();
                mhm.hitflags = MAttk::DEF_DIED | if grew { MAttk::MISS } else { MAttk::AGR_DIED };
                mhm.done = true;
                return;
            }
        }
        if mhm.damage != 0 {
            self.rustm(mdef, mwep, events);
        }
        let poisoned = self.arena.items[mwep].poisoned || self.permapoisoned(mwep);
        if poisoned && self.rn2(4) == 0 {
            self.mhitm_really_poison(magr, mattk, mdef, mhm, events);
        }
    }

    /// The species name of a cockatrice-like corpse (C `pmnames[NEUTRAL]`).
    pub(crate) fn petrifying_corpse(&self, obj: ItemId) -> Option<String> {
        if self.otyp(obj) != Some(K::CORPSE) {
            return None;
        }
        self.species_of(obj)
            .filter(|d| touch_petrifies(d))
            .map(|d| d.name.clone())
    }

    /// C `rn1(4, 3)` for gauntlets of power on the attacker, else 0.
    fn gop_bonus(&mut self, magr: ActorId) -> i32 {
        let marmg = self.which_armor(magr, WornMask::W_ARMG);
        if self.otyp(marmg) == Some(K::GAUNTLETS_OF_POWER) {
            return self.rn1(4, 3); // 3..6
        }
        0
    }
}
