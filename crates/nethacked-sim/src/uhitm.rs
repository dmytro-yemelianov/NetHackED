//! The hero's melee (C `uhitm.c`).

use nethacked_arena::{ActorId, ActorRecord, ItemId};
use nethacked_core::ac::ArmorSlot;
use nethacked_core::combat::{
    attack_hits, ordinary_hero_attribute_hit_bonus, ordinary_hero_strength_damage_bonus,
    to_hit_value,
};
use nethacked_i18n::BlowVerb;
use nethacked_types::{ArtifactKind, AttackType as At, ItemClass, Skill};
use rand::RngCore;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::weapon::{ammo_and_launcher, is_ammo, is_weptool, weapon_type, Target, WeaponObj};
use crate::world::SimulationWorld;
use crate::worm::slice_or_chop;

mod blow_msg;
mod checks;
mod hitmon;
mod mimic;
mod roll;
mod survived;
mod weapon_hit;

pub(crate) use checks::Shown;

/// C `hmon`'s attack mode (`enum hmon_atkmode_types`, hack.h:555).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hmon {
    /// `HMON_MELEE`: hand-to-hand.
    Melee,
    /// `HMON_THROWN`: thrown or fired.
    Thrown,
}

/// C `struct _hitmon_data`: the fields of a hit the engine has.
#[derive(Debug, Clone, Copy)]
pub(crate) struct HitData {
    pub(crate) dmg: i32,
    pub(crate) thrown: Hmon,
    /// C `gt.twohits` of a melee hit: 1 for the first of two, 2 for the
    /// second, 0 for a single hit.
    pub(crate) twohits: u8,
    pub(crate) use_weapon_skill: bool,
    pub(crate) train_weapon_skill: bool,
    pub(crate) get_dmg_bonus: bool,
    /// C `hittxt`: the blow said its own line.
    pub(crate) hittxt: bool,
}

impl HitData {
    pub(crate) fn new(thrown: Hmon, twohits: u8) -> Self {
        HitData {
            dmg: 0,
            thrown,
            twohits: if thrown == Hmon::Melee { twohits } else { 0 },
            use_weapon_skill: false,
            train_weapon_skill: false,
            get_dmg_bonus: true,
            hittxt: false,
        }
    }
}

impl SimulationWorld {
    pub(crate) fn resolve_combat(
        &mut self,
        attacker_id: ActorId,
        defender_id: ActorId,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if attacker_id != self.player_id {
            // C mattackm's caller aims it at the defender's square (fightm)
            self.attack.bhitpos = self.arena.actors.get(defender_id).map(|d| d.coord);
            self.attack.notonhead = false;
            self.mattackm(attacker_id, defender_id, &mut events);
            return events;
        }
        // C do_attack (uhitm.c:536-537), which runs before hitum
        if self.worn().twoweap() && !self.can_twoweapon(&mut events) {
            self.untwoweapon(&mut events);
        }
        self.hitum(defender_id, &mut events);
        events
    }

    /// The hero's weapon attack: one hit, or two with two weapons (or a
    /// martial artist's double punch), each answered by the target's
    /// `passive`. Returns whether `mon` lives. Not modelled: Cleaver's
    /// `hitum_cleave` (M7, cluster U-20); `mon_maybe_unparalyze` (M7-35);
    /// `go.override_confirmation` (Stormbringer, M7).
    // C: uhitm.c hitum
    fn hitum(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let wepbefore = self.uwep();
        let secondwep = if self.worn().twoweap() {
            self.uswapwep()
        } else {
            None
        };
        let oldumort = self.ending.umortality;
        let twohits = if self.uwep().is_some() {
            self.worn().twoweap()
        } else {
            self.double_punch()
        };
        let Some(at) = self.arena.actors.get(mon).map(|a| a.coord) else {
            return false;
        };
        let uwep = self.uwep();
        let (mut malive, mhit) = self.hitum_one(mon, (uwep, uwep), u8::from(twohits), events);
        let wep_was_destroyed = wepbefore.is_some() && self.uwep().is_none();
        self.passive(
            mon,
            self.uwep(),
            mhit,
            malive,
            At::Weapon,
            wep_was_destroyed,
            events,
        );
        // second attack for two-weapon combat or skilled unarmed combat;
        // won't occur if hero became paralyzed by passive counter-attack, or
        // if hero was killed by passive counter-attack and got life-saved,
        // or if monster was killed or knocked to different location
        let still_there = self.actor_at(at) == Some(mon);
        let stopped = self.hero_helpless() || self.ending.umortality > oldumort;
        if twohits && malive && still_there && !stopped && self.ending.game.is_none() {
            // C rolls the second to-hit with uswapwep, two weapons or not
            let roll = self.uswapwep();
            let mhit;
            (malive, mhit) = self.hitum_one(mon, (roll, secondwep), 2, events);
            // second passive counter-attack only occurs if second attack hits
            if mhit {
                let gone = secondwep.is_some() && self.uswapwep().is_none();
                self.passive(mon, secondwep, mhit, malive, At::Weapon, gone, events);
            }
        }
        malive
    }

    /// One of `hitum`'s attacks: the to-hit roll with `roll`, then
    /// `known_hitum` with `weapon`. Only the first exercises Dex. Whether
    /// `mon` lives, and whether the blow hit: a swallowed hero always hits.
    // C: uhitm.c hitum
    fn hitum_one(
        &mut self,
        mon: ActorId,
        (roll, weapon): (Option<ItemId>, Option<ItemId>),
        twohits: u8,
        events: &mut Vec<GameEvent>,
    ) -> (bool, bool) {
        let Some(attacker) = self.arena.actors.get(self.player_id).cloned() else {
            return (false, false);
        };
        let Some(defender) = self.arena.actors.get(mon).cloned() else {
            return (false, false);
        };
        let roll = roll.and_then(|id| self.weapon_obj(id));
        let weapon = weapon.and_then(|id| self.weapon_obj(id));
        let target = self.weapon_target(&defender);
        let target_ac = self.find_mac(mon);
        let tmp = self.find_roll_to_hit((mon, attacker.level), target_ac, roll.as_ref(), &target);
        let dieroll = self.rnd(20);
        let mut mhit = attack_hits(dieroll, tmp) || self.plight.uswallow;
        if attack_hits(dieroll, tmp) && twohits < 2 {
            self.exercise(Attr::Dex, true, events);
        }
        let hit = (self.player_id, &attacker, mon, &defender);
        let malive = self.known_hitum(hit, weapon.as_ref(), &target, &mut mhit, twohits, events);
        (malive, mhit)
    }

    /// The outcome of a rolled attack: a miss, or the hit's damage on the
    /// square the hero aims at (`bhitpos`). Returns whether the target lives.
    // not modelled: the conduct's `weaphit` (conducts, M7)
    // C: uhitm.c known_hitum
    fn known_hitum(
        &mut self,
        (attacker_id, attacker, defender_id, defender): (
            ActorId,
            &ActorRecord,
            ActorId,
            &ActorRecord,
        ),
        weapon: Option<&WeaponObj>,
        mon: &Target,
        mhit: &mut bool,
        twohits: u8,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if !*mhit {
            self.push_miss(attacker_id, attacker, defender_id, defender, events);
            return true;
        }
        let chop = weapon.is_some_and(slice_or_chop); // C remembers it: hmon may destroy the weapon
        let oldhp = self.arena.actors[defender_id].hp;
        // we hit the monster; be careful: it might die or be knocked into a
        // different location
        let at = self.attack.bhitpos.unwrap_or(defender.coord);
        self.attack.notonhead = self.arena.actors[defender_id].coord != at;
        let anger_guards = self.anger_guards(defender_id);
        let (damage, hittxt) = self.hmon_hitmon(weapon, mon, Hmon::Melee, twohits, events);
        let verb = (!hittxt).then(|| self.blow_verb(weapon));
        let artifact = weapon.and_then(|w| self.artifact_of(w.id));
        let hit = (attacker_id, attacker, defender_id, defender);
        self.attack.mkcorpstat_norevive = self.troll_baned(defender_id, weapon.map(|w| w.id));
        let destroyed = self.hero_lands_melee(hit, (damage, verb), (artifact, weapon), events);
        self.attack.mkcorpstat_norevive = false;
        self.hmon_after(defender_id, anger_guards, events);
        if destroyed {
            return false;
        }
        self.blow_survived(defender_id, (at, oldhp), chop, mhit, events);
        true
    }

    /// Bare hands at Skilled or better strike twice, sometimes.
    // C: uhitm.c double_punch
    fn double_punch(&mut self) -> bool {
        use nethacked_types::SkillLevel;
        let skl_lvl = self.hero.skills.level(Skill::BareHanded);
        if self.uwep().is_none()
            && self.worn_in(ArmorSlot::Shield).is_none()
            && skl_lvl > SkillLevel::Basic
        {
            let over = skl_lvl as i32 - SkillLevel::Basic as i32;
            return over > self.rn2(5) as i32;
        }
        false
    }

    /// The hero's to-hit value against `mon` with `weapon` (`None`: bare
    /// hands): C's base terms the core has (`to_hit_value`, `abon`), the
    /// rings of increase accuracy (`u.uhitinc`), then `hitval` and
    /// `weapon_hit_bonus` for the weapon attack. The other terms are
    /// listed at `to_hit_value`.
    // C: uhitm.c find_roll_to_hit
    fn find_roll_to_hit(
        &self,
        (mdef, level): (ActorId, u32),
        target_ac: i32,
        weapon: Option<&WeaponObj>,
        mon: &Target,
    ) -> i32 {
        let mut tmp = to_hit_value(level as i32, self.player_luck, 0, 0, target_ac)
            .saturating_add(self.hero_attribute_hit_bonus(level))
            .saturating_add(self.progress.uhitinc)
            .saturating_add(self.roll_to_hit_state(mdef));
        if let Some(w) = weapon {
            tmp += self.hitval(w, mon);
        }
        tmp + self.weapon_hit_bonus(weapon)
    }

    /// The damage of a landed hit, with the skill's bonus and practice, and
    /// whether the blow said its own line (C `hmd.hittxt`).
    // not modelled, all M7: poisoned weapons, `hmon_hitmon_poison` and its `xkilled`; `shade_miss`'s
    // line; jousting; what `hmon_hitmon_stagger` does after its draw; `u.umconf`, `nohandglow` and
    // `resist`; `hmon_hitmon_msg_silver`. `first_weapon_hit`, a livelog line (M8)
    // C: uhitm.c hmon_hitmon (the damage)
    pub(crate) fn hmon_hitmon(
        &mut self,
        obj: Option<&WeaponObj>,
        mon: &Target,
        thrown: Hmon,
        twohits: u8,
        events: &mut Vec<GameEvent>,
    ) -> (u32, bool) {
        let mut hmd = HitData::new(thrown, twohits);
        self.hmon_hitmon_do_hit(&mut hmd, obj, mon, events);
        if hmd.dmg > 0 {
            self.hmon_hitmon_dmg_recalc(&mut hmd, obj, events);
        }
        if hmd.dmg < 1 {
            hmd.dmg = i32::from(hmd.get_dmg_bonus && !mon.shade);
        }
        let unarmed = [self.worn.uwep, self.worn.uarm, self.worn.uarms] == [None; 3];
        if unarmed && hmd.dmg > 1 && thrown == Hmon::Melee && self.hero.polymorph.is_none() {
            self.rnd(100); // hmon_hitmon_stagger
        }
        (hmd.dmg as u32, hmd.hittxt)
    }

    // not modelled: a stone missile through a xorn or an earth elemental,
    // its `hit` with `mshot_xname` and its `wakeup` (M7); the name kept
    // for the silver and poison lines, `cxname` (M7); a shade's
    // `shade_aware` (M7)
    // C: uhitm.c hmon_hitmon_do_hit
    fn hmon_hitmon_do_hit(
        &mut self,
        hmd: &mut HitData,
        obj: Option<&WeaponObj>,
        mon: &Target,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(obj) = obj else {
            self.hmon_hitmon_barehands(hmd);
            return;
        };
        let weapon_class = matches!(obj.class, ItemClass::Weapon | ItemClass::Gem);
        if weapon_class || is_weptool(obj.class, obj.skill) {
            self.hmon_hitmon_weapon(hmd, obj, mon, events);
        } else {
            // not modelled: hmon_hitmon_potion and hmon_hitmon_misc_obj
            // (C's weight-based damage of a non-weapon, its eggs, cream pies
            // and potions: objects, M7); the engine
            // rolls the item's die, else rnd(2).
            let die = if mon.big { obj.ldam } else { obj.sdam };
            let die = if die == 0 { 2 } else { die };
            hmd.dmg = self.rnd(die) as i32;
        }
    }

    /// Not modelled: a shade takes no damage (M7); `special_dmgval`,
    /// blessed gloves' and silver rings' extra damage (M3: K1's list
    /// leaves it out, and silver needs the material, an extraction).
    // C: uhitm.c hmon_hitmon_barehands
    fn hmon_hitmon_barehands(&mut self, hmd: &mut HitData) {
        hmd.dmg = self.rnd(if self.martial_bonus() { 4 } else { 2 }) as i32;
        hmd.use_weapon_skill = true;
        hmd.train_weapon_skill = hmd.dmg > 1;
    }

    /// The ring, Str and skill bonuses of a hit, and its practice: every
    /// hit that gets a bonus takes `u.udaminc` (the rings of increase
    /// damage) whole; each of two hits gets 3/4 of the Str bonus, a
    /// two-handed melee hit 3/2, and fired ammunition none.
    // C: uhitm.c hmon_hitmon_dmg_recalc
    pub(crate) fn hmon_hitmon_dmg_recalc(
        &mut self,
        hmd: &mut HitData,
        obj: Option<&WeaponObj>,
        events: &mut Vec<GameEvent>,
    ) {
        let mut dmgbonus = 0;
        let uwep = self.uwep().and_then(|id| self.weapon_obj(id));
        let launched = obj.is_some_and(|o| ammo_and_launcher(o, uwep.as_ref()));
        if hmd.get_dmg_bonus {
            // for dual attacks, udaminc applies to both, and two-handed
            // weapons use it as-is
            dmgbonus = self.progress.udaminc;
            // throwing using a propellor gets an increase-damage bonus
            // but not a strength one; other attacks get both
            if hmd.thrown != Hmon::Thrown || !launched {
                let mut strbonus = self.hero_strength_damage_bonus();
                let absbonus = strbonus.abs();
                if hmd.twohits != 0 {
                    strbonus = ((3 * absbonus + 2) / 4) * strbonus.signum();
                } else if hmd.thrown == Hmon::Melee && uwep.as_ref().is_some_and(|w| w.bimanual) {
                    strbonus = ((3 * absbonus + 1) / 2) * strbonus.signum();
                }
                dmgbonus += strbonus;
            }
        }
        if hmd.use_weapon_skill {
            let skillwep = if obj.is_some_and(|o| is_ammo(o.class, o.skill)) && launched {
                uwep.as_ref()
            } else {
                obj
            };
            dmgbonus += self.weapon_dam_bonus(skillwep);
            // [this assumes that `!thrown' implies wielded...]
            if hmd.train_weapon_skill {
                let wtype = if hmd.thrown == Hmon::Thrown {
                    weapon_type(skillwep)
                } else {
                    self.uwep_skill_type()
                };
                self.use_skill(wtype, 1, events);
            }
        }
        hmd.dmg += dmgbonus;
        // don't let penalty, if bonus is negative, turn a hit into a miss
        if hmd.dmg < 1 {
            hmd.dmg = 1;
        }
    }

    /// The signature artifact of `id`: C `obj->oartifact`, the record's `artifact_id`, never
    /// the name (a hero may `#name` a sword "Excalibur").
    fn artifact_of(&self, id: ItemId) -> Option<ArtifactKind> {
        let w = self.arena.items.get(id)?;
        match w.artifact_id.as_deref()? {
            "ART_EXCALIBUR" => Some(ArtifactKind::Excalibur),
            "ART_VORPAL_BLADE" => Some(ArtifactKind::VorpalBlade),
            "ART_MJOLLNIR" => Some(ArtifactKind::Mjollnir),
            "ART_MAGICBANE" => Some(ArtifactKind::Magicbane),
            "ART_EYE_OF_THE_AETHIOPICA" => Some(ArtifactKind::EyeOfTheAethiopica),
            _ => None,
        }
    }

    /// C `abon()` for an ordinary hero. C's form branch needs adj_lev and a
    /// separate form-level term; leave that partial path unchanged rather
    /// than applying human bonuses.
    pub(crate) fn hero_attribute_hit_bonus(&self, level: u32) -> i32 {
        if self.hero.polymorph.is_some() {
            return 0;
        }
        ordinary_hero_attribute_hit_bonus(self.acurr(Attr::Str), self.acurr(Attr::Dex), level)
    }

    /// C `dbon()`, which returns zero while polymorphed.
    pub(crate) fn hero_strength_damage_bonus(&self) -> i32 {
        if self.hero.polymorph.is_some() {
            return 0;
        }
        ordinary_hero_strength_damage_bonus(self.acurr(Attr::Str))
    }

    /// A landed hero hit: the artifact's damage, the vorpal blade's
    /// beheading, the damage and the target's waking. Returns whether it
    /// died of the blow (C `hmd.destroyed`).
    fn hero_lands_melee(
        &mut self,
        (attacker_id, attacker, defender_id, defender): (
            ActorId,
            &ActorRecord,
            ActorId,
            &ActorRecord,
        ),
        (damage, verb): (u32, Option<BlowVerb>),
        (artifact, weapon): (Option<ArtifactKind>, Option<&WeaponObj>),
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let is_demon_or_undead = self
            .ruleset
            .monster_for_actor(defender)
            .is_some_and(|m| m.is_demon_or_undead());

        let mut final_damage = damage;
        if let Some(art) = artifact {
            final_damage = nethacked_core::artifacts_wands::resolve_artifact_damage(
                art,
                final_damage,
                is_demon_or_undead,
            );
        }

        let decap = artifact == Some(ArtifactKind::VorpalBlade) && (self.rng.next_u32() % 20) == 0;
        if decap {
            let who = self.mon_nam(defender);
            events.push(GameEvent::LogMessage {
                text: nethacked_i18n::Messages::vorpal_decapitate(&who, self.locale),
            });
        }
        let destroyed = decap || final_damage >= defender.hp;
        self.hmon_hitmon_pet(defender_id, final_damage, destroyed, events);
        let lethal = self.land_hit(
            attacker_id,
            attacker,
            defender_id,
            defender,
            final_damage,
            decap,
            events,
        );
        // C hmd.destroyed: it died of the blow, also when life saving brought
        // it back; known_hitum's `malive` is its negation
        if lethal || final_damage >= defender.hp {
            return true;
        }
        let split = self.hmon_hitmon_splitmon(defender_id, weapon, events);
        let verb = verb.filter(|_| !split);
        self.hmon_hitmon_msg_hit(defender_id, verb, final_damage, events);
        // C hmon_hitmon (uhitm.c:1923-1926): a surviving target is woken
        self.wakeup(defender_id, true, events);
        self.hero_knockback(defender_id, final_damage, events)
    }
}

#[cfg(test)]
mod artifact_tests {
    use super::*;
    use nethacked_arena::ItemLocation;
    use nethacked_data::{create_item_record, ItemKindId};
    use nethacked_types::Buc;

    #[test]
    fn an_artifact_is_the_record_s_artifact_not_its_name() {
        // C asks `obj->oartifact`; a hero may #name any long sword "Excalibur"
        let mut sim = SimulationWorld::new_with_seed(5);
        let at = ItemLocation::CarriedBy(sim.player_id);
        let real = sim.arena.spawn_item(create_item_record(
            ItemKindId::ART_EXCALIBUR,
            at.clone(),
            Buc::Uncursed,
        ));
        assert_eq!(sim.artifact_of(real), Some(ArtifactKind::Excalibur));
        let mut plain = create_item_record(ItemKindId::LONG_SWORD, at, Buc::Uncursed);
        plain.name = "Excalibur".into();
        let plain = sim.arena.spawn_item(plain);
        assert_eq!(sim.artifact_of(plain), None);
        // the real one keeps its artifact under any name
        sim.arena.items.get_mut(real).unwrap().name = "Sir Bob's sword".into();
        assert_eq!(sim.artifact_of(real), Some(ArtifactKind::Excalibur));
    }
}
