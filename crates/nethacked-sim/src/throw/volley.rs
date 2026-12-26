//! The volley: C `throw_obj`, its multishot and `endmultishot`.

use nethacked_arena::ItemId;
use nethacked_data::ruleset::role_monster;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId, Prop, RaceId, RoleId};
use nethacked_i18n::Messages;
use nethacked_types::{Direction, ItemClass, Skill, SkillLevel};

use super::Shot;
use crate::attributes::STR19_25;
use crate::events::GameEvent;
use crate::weapon::{ammo_and_launcher, is_ammo, weapon_type, WeaponObj};
use crate::world::{say, SimulationWorld};
use crate::Attr;

/// C `multishot_class_bonus(pm, ammo, launcher)` (dothrow.c:39): a volley
/// bonus of the role (or the monster) `pm` for its own missiles.
// C: dothrow.c multishot_class_bonus
pub(crate) fn multishot_class_bonus(
    pm: Option<MonsterSpeciesId>,
    ammo: &WeaponObj,
    launcher: Option<&WeaponObj>,
) -> u32 {
    use MonsterSpeciesId as M;
    let skill = ammo.skill;
    let ya_yumi = ammo.otyp == Some(K::YA) && launcher.is_some_and(|l| l.otyp == Some(K::YUMI));
    let bonus = match pm {
        // give bonus for low-tech gear
        Some(M::CAVE_DWELLER) => {
            skill == Some((Skill::Sling, true)) || skill == Some((Skill::Spear, false))
        }
        // allow higher volley count despite skill limitation
        Some(M::MONK) => skill == Some((Skill::Shuriken, true)),
        // arbitrary; encourage use of other missiles beside daggers
        Some(M::RANGER) => skill != Some((Skill::Dagger, false)),
        // possibly should add knives...
        Some(M::ROGUE) => skill == Some((Skill::Dagger, false)),
        Some(M::NINJA) => {
            let own = skill == Some((Skill::Shuriken, true)) || skill == Some((Skill::Dart, true));
            return u32::from(own) + u32::from(ya_yumi); // FALLTHROUGH to the Samurai
        }
        // role-specific launcher and its ammo
        Some(M::SAMURAI) => ya_yumi,
        _ => false,
    };
    u32::from(bonus)
}

impl SimulationWorld {
    /// Throw `obj` toward `dir` (`None`: getdir was cancelled): the checks,
    /// the volley's size and each missile's flight, then C's
    /// `unsplit_stack`: what is left of getobj's split-off part (`split`,
    /// the part and its stack, C `save_osplit`) goes back into the stack.
    /// Returns whether time passes (C `ECMD_TIME`). Gold is the purse's and
    /// never comes here ([`Self::dothrow_gold`]).
    // C: dothrow.c throw_obj
    pub(crate) fn throw_obj(
        &mut self,
        obj: ItemId,
        shotlimit: u32,
        dir: Option<Direction>,
        split: Option<(ItemId, ItemId)>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let (time, left) = self.throw_checked(obj, shotlimit, dir, split, events);
        // C unsplit_stack: not when all of it left or it is the quiver
        if let (Some(left), Some((child, parent))) = (left, split) {
            if Some(left) != self.uquiver() && (left == child || left == parent) {
                self.unsplitobj(child, parent, events);
            }
        }
        time
    }

    /// C has the way of the missile in `u.dx`, `u.dy` and `u.dz` itself.
    // C: dothrow.c throwit
    pub(super) fn way_of_shot(&mut self, shot: &Shot) {
        let (dx, dy) = (shot.dx as i32, shot.dy as i32);
        self.plight.set_udir(dx, dy, shot.dz);
    }

    /// `throw_obj` before its `unsplit_stack` label: whether time passes,
    /// and `obj` unless all of it left the inventory or the game ended.
    fn throw_checked(
        &mut self,
        obj: ItemId,
        shotlimit: u32,
        dir: Option<Direction>,
        split: Option<(ItemId, ItemId)>,
        events: &mut Vec<GameEvent>,
    ) -> (bool, Option<ItemId>) {
        // C: no direction specified, so cancel the throw (ECMD_CANCEL)
        let Some(dir) = dir.and_then(|dir| self.getdir(dir, events)) else {
            return (false, Some(obj));
        };
        if !self.canletgo(obj, "throw", events) {
            return (false, Some(obj));
        }
        if let Some(time) = self.throw_too_heavy(obj, events) {
            return (time, Some(obj));
        }
        if dir == Direction::None {
            say(events, Messages::throw_at_yourself(self.locale));
            return (false, Some(obj));
        }
        events.extend(self.u_wipe_engr(2));
        if self.throw_corpse_stones(obj, events) {
            return (true, None);
        }
        if self.welded_learn(Some(obj)) {
            self.weldmsg(Some(obj), events);
            return (true, Some(obj));
        }
        if self.is_wet_towel(obj) {
            self.dry_a_towel(obj, -1, false, events);
        }
        let Some(wobj) = self.weapon_obj(obj) else {
            return (false, Some(obj));
        };
        let multishot = self.multishot(&wobj, shotlimit);
        let uwep = self.uwep().and_then(|w| self.weapon_obj(w));
        let mut shot = Shot::new(dir, self.hero_coord());
        shot.split = split;
        shot.s = ammo_and_launcher(&wobj, uwep.as_ref());
        if multishot > 1 || shotlimit > 0 {
            let name = self.obj_name_observe(obj);
            let line = Messages::you_volley(shot.s, multishot, name.obj(), self.locale);
            say(events, &line);
        }
        (shot.o, shot.n) = (wobj.otyp, multishot);
        (true, self.volley(obj, &mut shot, events))
    }

    /// Mjollnir out of the hand or too heavy for it, or a boulder: whether
    /// the refusal takes time.
    // C: dothrow.c throw_obj
    fn throw_too_heavy(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> Option<bool> {
        let mjollnir = self.is_art(Some(obj), "ART_MJOLLNIR");
        if mjollnir && self.uwep() != Some(obj) {
            let name = self.the_xname_observe(obj);
            say(events, &Messages::must_be_wielded(&name, self.locale));
            return Some(false);
        }
        let boulder = self.otyp(obj) == Some(K::BOULDER)
            && !(self.youmonst_data()).is_some_and(nethacked_data::mondata::throws_rocks);
        if (mjollnir && self.acurr(Attr::Str) < STR19_25) || boulder {
            say(events, Messages::its_too_heavy(self.locale));
            return Some(true);
        }
        None
    }

    /// C `throw_obj`'s loop: `shot.n` missiles off `obj`, one at a time.
    /// Returns what is left of `obj` (`None`: all of it left the inventory,
    /// or the game ended).
    fn volley(
        &mut self,
        obj: ItemId,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) -> Option<ItemId> {
        let wep_mask = self.owornmask(obj);
        let mut obj = Some(obj);
        shot.i = 1;
        while shot.i <= shot.n {
            let Some(stack) = obj else { break };
            let twoweap = self.worn().twoweap();
            let (otmp, last) = self.take_one_to_throw(stack, shot, events);
            if last {
                obj = None;
            }
            let umortality = self.ending.umortality;
            self.throwit(otmp, wep_mask, twoweap, shot, events);
            if self.ending.umortality != umortality {
                if self.ending.game.is_some() {
                    // C done(): the game is over, nothing more is thrown
                    return None;
                }
                // C: end.c savelife -> endmultishot(FALSE)
                self.endmultishot(shot, false, events);
            }
            self.encumber_msg(events);
            shot.i += 1;
        }
        obj
    }

    /// One object of the volley out of the inventory (dothrow.c
    /// throw_obj): split one off a stack, or take the last one off its
    /// slot. Returns the thrown object and whether the stack is gone.
    fn take_one_to_throw(
        &mut self,
        stack: ItemId,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) -> (ItemId, bool) {
        let quan = self.arena.items.get(stack).map_or(0, |i| i.quantity);
        let otmp = if quan > 1 {
            let part = self.splitobj(stack, 1);
            shot.split = Some((part, stack));
            part
        } else {
            if self.owornmask(stack).bits() != 0 {
                self.remove_worn_item(stack, false, events);
            }
            stack
        };
        self.freeinv(otmp, events);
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
        let impaired = self.confusion() || self.stunned();
        if obj.quan <= 1 || !launcher_ok || impaired {
            return multishot;
        }
        let role = self.role_id;
        let skill = obj.skill;
        let fumbling = self.uprop(Prop::Fumbling);
        let weakmultishot = matches!(role, Some(RoleId::Wizard | RoleId::Priest))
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
        multishot += multishot_class_bonus(role.map(role_monster), obj, uwep.as_ref());
        if !weakmultishot {
            multishot += self.race_multishot(obj, uwep.as_ref());
            // the hero's own quest artifact shoots one more
            let own = uwep.as_ref().is_some_and(|u| self.is_quest_artifact(u.id));
            multishot += u32::from(own && ammo_and_launcher(obj, uwep.as_ref()));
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
        let killer = format!("throwing {} bare-handed", self.killer_xname_observe(obj));
        self.instapetrify(&killer, events);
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
