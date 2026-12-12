//! The volley: C `throw_obj`, its multishot and `endmultishot`.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId, Prop, RaceId, RoleId};
use nethacked_i18n::Messages;
use nethacked_types::{Direction, ItemClass, Skill, SkillLevel};

use super::Shot;
use crate::events::GameEvent;
use crate::weapon::{ammo_and_launcher, is_ammo, weapon_type, WeaponObj};
use crate::world::{say, SimulationWorld};
use crate::Attr;

/// C `multishot_class_bonus` (dothrow.c:39) for the engine's roles: the
/// Rogue's daggers and the Monk's shuriken.
fn multishot_class_bonus(role: Option<RoleId>, ammo: &WeaponObj) -> u32 {
    let skill = ammo.skill;
    match role {
        Some(RoleId::Monk) if skill == Some((Skill::Shuriken, true)) => 1,
        Some(RoleId::Rogue) if skill == Some((Skill::Dagger, false)) => 1,
        _ => 0,
    }
}

impl SimulationWorld {
    /// Throw `obj` toward `dir`: the checks, the volley's size and each
    /// missile's flight. Returns whether time passes (C `ECMD_TIME`). Not
    /// modelled: gold (`throw_gold`, M5-32), Mjollnir (M7), a boulder
    /// (`throws_rocks` forms, M7), a wet towel (M7), the quest artifact's
    /// bonus (M7), the Cave Dweller, Ranger, Ninja and Samurai bonuses
    /// (not engine roles) and `unsplitobj` of a refused split (A2 splits
    /// nothing before `t`).
    // C: dothrow.c throw_obj
    pub(crate) fn throw_obj(
        &mut self,
        obj: ItemId,
        shotlimit: u32,
        dir: Direction,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if !self.canletgo(obj, "throw", events) {
            return false;
        }
        if dir == Direction::None {
            say(events, Messages::throw_at_yourself(self.locale));
            return false;
        }
        events.extend(self.u_wipe_engr(2));
        if self.throw_corpse_stones(obj, events) {
            return true;
        }
        if self.welded(Some(obj)) {
            self.weldmsg(Some(obj), events);
            return true;
        }
        let Some(wobj) = self.weapon_obj(obj) else {
            return false;
        };
        let multishot = self.multishot(&wobj, shotlimit);
        let uwep = self.uwep().and_then(|w| self.weapon_obj(w));
        let mut shot = Shot::new(dir, self.hero_coord());
        shot.s = ammo_and_launcher(&wobj, uwep.as_ref());
        if multishot > 1 || shotlimit > 0 {
            let name = self.obj_name(obj);
            let line = Messages::you_volley(shot.s, multishot, name.obj(), self.locale);
            say(events, &line);
        }
        let wep_mask = self.owornmask(obj);
        (shot.o, shot.n) = (wobj.otyp, multishot);
        let mut obj = Some(obj);
        shot.i = 1;
        while shot.i <= shot.n {
            let Some(stack) = obj else { break };
            let twoweap = self.worn().twoweap();
            let (otmp, last) = self.take_one_to_throw(stack);
            if last {
                obj = None;
            }
            let umortality = self.ending.umortality;
            self.throwit(otmp, wep_mask, twoweap, &mut shot, events);
            if self.ending.umortality != umortality {
                if self.ending.game.is_some() {
                    // C done(): the game is over, nothing more is thrown
                    break;
                }
                // C: end.c savelife -> endmultishot(FALSE)
                self.endmultishot(&mut shot, false, events);
            }
            self.encumber_msg(events);
            shot.i += 1;
        }
        true
    }

    /// One object of the volley out of the inventory (dothrow.c
    /// throw_obj): split one off a stack, or take the last one off its
    /// slot. Returns the thrown object and whether the stack is gone.
    fn take_one_to_throw(&mut self, stack: ItemId) -> (ItemId, bool) {
        let quan = self.arena.items.get(stack).map_or(0, |i| i.quantity);
        let otmp = if quan > 1 {
            self.splitobj(stack, 1)
        } else {
            // C remove_worn_item(otmp, FALSE)
            if Some(stack) == self.uwep() {
                self.uwepgone();
            }
            if Some(stack) == self.uswapwep() {
                self.uswapwepgone();
            }
            if Some(stack) == self.uquiver() {
                self.uqwepgone();
            }
            stack
        };
        // C freeinv
        if let Some(item) = self.arena.items.get_mut(otmp) {
            item.location = ItemLocation::Limbo;
        }
        (otmp, quan <= 1)
    }

    /// C `throw_obj`'s multishot (dothrow.c:161-238): the volley's size,
    /// one `rnd` (two for a weak crossbow).
    fn multishot(&mut self, obj: &WeaponObj, shotlimit: u32) -> u32 {
        let mut multishot = 1;
        let uwep = self.uwep().and_then(|w| self.weapon_obj(w));
        let launcher_ok = if is_ammo(obj.class, obj.skill) {
            ammo_and_launcher(obj, uwep.as_ref())
        } else {
            obj.class == ItemClass::Weapon
        };
        let impaired = {
            let t = &self.hero.afflictions.transient;
            t.confused > 0 || t.stunned > 0
        };
        if obj.quan <= 1 || !launcher_ok || impaired {
            return multishot;
        }
        let role = self.role_id;
        let skill = obj.skill;
        let fumbling = self.uprop(Prop::Fumbling);
        let weakmultishot = matches!(role, Some(RoleId::Wizard))
            || (role == Some(RoleId::Healer) && skill != Some((Skill::Knife, false)))
            || (role == Some(RoleId::Tourist) && skill != Some((Skill::Dart, true)))
            || fumbling.intrinsic != 0
            || fumbling.extrinsic != 0
            || self.acurr(Attr::Dex) <= 6;
        let level =
            weapon_type(Some(obj)).map_or(SkillLevel::Restricted, |s| self.hero.skills.level(s));
        if level == SkillLevel::Expert {
            multishot += 1;
        }
        if matches!(level, SkillLevel::Expert | SkillLevel::Skilled) && !weakmultishot {
            multishot += 1;
        }
        multishot += multishot_class_bonus(role, obj);
        if !weakmultishot {
            multishot += self.race_multishot(obj, uwep.as_ref());
        }
        let crossbow = skill == Some((Skill::Crossbow, true));
        let gnome = self.hero_race == RaceId::Gnome;
        let weak_arm = self.acurrstr() < if gnome { 16 } else { 18 };
        if multishot > 1 && crossbow && ammo_and_launcher(obj, uwep.as_ref()) && weak_arm {
            multishot = self.rnd(multishot);
        }
        multishot = self.rnd(multishot).min(obj.quan);
        if shotlimit > 0 && multishot > shotlimit {
            multishot = shotlimit;
        }
        multishot
    }

    /// The racial volley bonus (dothrow.c:194-210).
    fn race_multishot(&self, obj: &WeaponObj, uwep: Option<&WeaponObj>) -> u32 {
        let otyp = |w: Option<&WeaponObj>| w.and_then(|w| w.otyp);
        let bonus = match self.hero_race {
            RaceId::Elf => obj.otyp == Some(K::ELVEN_ARROW) && otyp(uwep) == Some(K::ELVEN_BOW),
            RaceId::Orc => obj.otyp == Some(K::ORCISH_ARROW) && otyp(uwep) == Some(K::ORCISH_BOW),
            RaceId::Gnome => obj.skill == Some((Skill::Crossbow, true)),
            RaceId::Human | RaceId::Dwarf => false,
        };
        u32::from(bonus)
    }

    /// A cockatrice corpse thrown bare-handed (dothrow.c:139-149): the
    /// stoning; whether the game ended.
    fn throw_corpse_stones(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        if self
            .worn_in(nethacked_core::ac::ArmorSlot::Gloves)
            .is_some()
        {
            return false;
        }
        let Some(item) = self.arena.items.get(obj) else {
            return false;
        };
        let petrifies = self
            .corpse_def(item)
            .filter(|_| item.corpse_species.is_some())
            .filter(|m| {
                // C touch_petrifies
                matches!(
                    m.id,
                    Some(MonsterSpeciesId::COCKATRICE | MonsterSpeciesId::CHICKATRICE)
                )
            });
        let Some(species) = petrifies.map(|m| m.name.clone()) else {
            return false;
        };
        if self.stone_resistance() {
            return false;
        }
        let line = Messages::throw_corpse_bare_handed(&species, self.locale);
        say(events, &line);
        let killer = format!("throwing {} bare-handed", self.killer_xname(obj));
        self.instapetrify_wielded(&killer, events);
        self.ending.game.is_some()
    }

    /// C `endmultishot(verbose)`: the volley stops after this missile.
    // C: dothrow.c endmultishot
    pub(crate) fn endmultishot(&self, shot: &mut Shot, verbose: bool, events: &mut Vec<GameEvent>) {
        if shot.i < shot.n {
            if verbose {
                let line = Messages::stop_volley(shot.s, shot.i, self.locale);
                say(events, &line);
            }
            shot.n = shot.i;
        }
    }
}
