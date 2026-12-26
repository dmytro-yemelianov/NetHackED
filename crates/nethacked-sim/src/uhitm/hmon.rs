//! A hit of the hero, from its damage to the target's end (C `uhitm.c`
//! `hmon` and `hmon_hitmon`).

use nethacked_arena::ActorId;
use nethacked_data::mondata::passes_rocks;
use nethacked_i18n::Messages;
use nethacked_types::ItemClass;

use super::{HitData, Hmon};
use crate::events::GameEvent;
use crate::mdeath::XKILL_NOMSG;
use crate::missile::hero::stone_missile;
use crate::throw::Shot;
use crate::weapon::{ammo_and_launcher, is_ammo, is_weptool, weapon_type, Target, WeaponObj};
use crate::world::{say, SimulationWorld};

/// How the hero strikes: what C hands to `hmon` besides the target and the
/// object, and the globals it reads.
#[derive(Clone, Copy)]
pub(crate) struct Blow<'a> {
    pub(crate) thrown: Hmon,
    /// C `gt.twohits`: 1 and 2 of two hits, 0 of a single one.
    pub(crate) twohits: u8,
    pub(crate) dieroll: i32,
    /// C `gm.m_shot` and `gb.bhitpos` of a missile.
    pub(crate) shot: Option<&'a Shot>,
}

impl Blow<'_> {
    /// An object that no hand sends off strikes, with the roll `dieroll`.
    pub(crate) fn of_object(thrown: Hmon, dieroll: i32) -> Self {
        Blow {
            thrown,
            twohits: 0,
            dieroll,
            shot: None,
        }
    }
}

impl SimulationWorld {
    /// C `hmon(mon, obj, thrown, dieroll)`: the hero hits `mon` with `obj`
    /// (`None`: bare hands). Whether it lives.
    // C: uhitm.c hmon
    pub(crate) fn hmon(
        &mut self,
        mon: ActorId,
        obj: Option<&WeaponObj>,
        blow: Blow<'_>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let anger_guards = self.anger_guards(mon);
        let lives = self.hmon_hitmon(mon, obj, blow, events);
        self.hmon_after(mon, anger_guards, events);
        lives
    }

    /// C `hmon_hitmon`: the guts of `hmon`.
    // not modelled: `first_weapon_hit`, a livelog line (M8)
    // C: uhitm.c hmon_hitmon
    fn hmon_hitmon(
        &mut self,
        mon: ActorId,
        obj: Option<&WeaponObj>,
        blow: Blow<'_>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let target = self.weapon_target(mon);
        let m_id = self.arena.actors[mon].mon.m_id;
        let mut hmd = HitData::new(blow);
        let unarmed = [self.worn.uwep, self.worn.uarm, self.worn.uarms] == [None; 3];
        self.hmon_hitmon_do_hit(&mut hmd, obj, &target, events);
        if let Some(lives) = hmd.doreturn {
            return lives;
        }
        if hmd.dmg > 0 {
            self.hmon_hitmon_dmg_recalc(&mut hmd, obj, events);
        }
        if let Some(obj) = obj.filter(|_| hmd.ispoisoned) {
            self.hmon_hitmon_poison(&mut hmd, mon, obj, events);
        }
        if hmd.dmg < 1 {
            // C reads mon->data again: a potion may have changed it
            let shade = self.weapon_target(mon).shade;
            hmd.dmg = i32::from(hmd.get_dmg_bonus && !shade);
            if shade && !hmd.hittxt && !matches!(blow.thrown, Hmon::Thrown | Hmon::Kicked) {
                // this gives "harmlessly passes through" feedback even when
                // hero doesn't see it happen; presumably sensed by touch?
                let who = (self.player_id, mon);
                hmd.hittxt = self.shade_miss(who, obj.map(|o| o.id), false, true, events);
            }
        }
        let pushes = self.hmon_throws_back(&mut hmd, mon, obj, unarmed, events);
        self.hmon_hurts(&mut hmd, mon, blow, events);
        if hmd.offmap {
            self.with_migrant(m_id, |w, mon| {
                w.hmon_tells(&mut hmd, mon, obj, blow, events);
            });
        } else {
            self.hmon_tells(&mut hmd, mon, obj, blow, events);
        }
        if !hmd.destroyed && !hmd.offmap {
            self.wakeup(mon, true, events);
            hmd.destroyed = pushes && self.hero_knockback(mon, hmd.dmg as u32, events);
        }
        !hmd.destroyed
    }

    /// `hmon_hitmon` from the pet she hurt to the confusion out of her hands,
    /// which C does to one knocked off the level too.
    // C: part of uhitm.c hmon_hitmon
    fn hmon_tells(
        &mut self,
        hmd: &mut HitData,
        mon: ActorId,
        obj: Option<&WeaponObj>,
        blow: Blow<'_>,
        events: &mut Vec<GameEvent>,
    ) {
        self.hmon_hitmon_pet(mon, hmd.dmg as u32, hmd.destroyed, events);
        let splits = !hmd.offmap && self.hand_to_hand(blow.thrown);
        if splits && self.hmon_hitmon_splitmon(mon, obj, events) {
            hmd.hittxt = true;
        }
        self.hmon_hitmon_msg_hit(hmd, mon, obj, blow, events);
        if let Some(obj) = obj.filter(|_| hmd.dryit) {
            self.dry_a_towel(obj.id, -1, true, events);
        }
        if hmd.silvermsg {
            self.hmon_hitmon_msg_silver(hmd, mon, events);
        }
        if hmd.lightobj {
            self.hmon_hitmon_msg_lightobj(hmd, mon, events);
        }
        self.hmon_ends(hmd, mon, obj, events);
    }

    /// A joust or a martial artist's fist may throw the target back before it
    /// is hurt. Whether a weapon's blow may do so at the end (C
    /// `maybe_knockback`).
    // C: part of uhitm.c hmon_hitmon
    fn hmon_throws_back(
        &mut self,
        hmd: &mut HitData,
        mon: ActorId,
        obj: Option<&WeaponObj>,
        unarmed: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let melee = hmd.dmg > 1 && hmd.thrown == Hmon::Melee && !self.hero.upolyd();
        if let Some(lance) = obj.filter(|_| hmd.jousting != 0) {
            self.hmon_hitmon_jousting(hmd, mon, lance, events);
        } else if unarmed && melee && obj.is_none() {
            self.hmon_hitmon_stagger(hmd, mon, events);
        } else {
            return !unarmed && melee; // `hero_knockback` asks for the rest
        }
        false
    }

    /// C `mon->mhp -= hmd.dmg` and what it says of the target.
    // C: part of `hmon_hitmon` (uhitm.c)
    fn hmon_hurts(
        &mut self,
        hmd: &mut HitData,
        mon: ActorId,
        blow: Blow<'_>,
        events: &mut Vec<GameEvent>,
    ) {
        if hmd.already_killed {
            hmd.destroyed = true;
            return;
        }
        // jousting can lead to mintrap() and migrate_to_level()
        hmd.offmap = self.arena.actors.get(mon).is_none();
        let Some(m) = self.struck_record(mon) else {
            return;
        };
        // a level-draining artifact may have taken more off its max HP
        m.hp = m.hp.saturating_sub(hmd.dmg as u32).min(m.max_hp);
        hmd.destroyed = m.hp == 0;
        m.is_dead = hmd.destroyed;
        if blow.shot.is_some() || blow.thrown == Hmon::Melee {
            events.push(GameEvent::AttackLanded {
                attacker: self.player_id,
                target: mon,
                damage: hmd.dmg as u32,
                lethal: hmd.destroyed,
            });
        }
    }

    /// The end of `hmon_hitmon`'s lines: the poison's, the kill or the
    /// confusion out of the hero's hands, and the poison's going.
    // C: part of `hmon_hitmon` (uhitm.c)
    fn hmon_ends(
        &mut self,
        hmd: &mut HitData,
        mon: ActorId,
        obj: Option<&WeaponObj>,
        events: &mut Vec<GameEvent>,
    ) {
        if let Some(obj) = obj.filter(|_| hmd.unpoisonmsg) {
            hmd.saved_oname = self.cxname_observe(obj.id); // no longer "poisoned"
        }
        if hmd.needpoismsg {
            let line = Messages::ohitmon_poison_resisted(&self.monster_view(mon), self.locale);
            say(events, &line);
        }
        if hmd.poiskilled {
            say(events, Messages::ohitmon_poison_deadly(self.locale));
            if !hmd.already_killed {
                self.xkilled(mon, XKILL_NOMSG, events);
            }
            hmd.destroyed = true;
        } else if hmd.destroyed {
            if !hmd.already_killed {
                self.hero_blow_kills(mon, obj.map(|o| o.id), events);
            }
        } else if self.hero.umconf != 0 && self.hand_to_hand(hmd.thrown) {
            self.hands_confuse(mon, events);
        }
        if hmd.unpoisonmsg {
            say(
                events,
                &Messages::no_longer_poisoned(&hmd.saved_oname, self.locale),
            );
        }
    }

    /// C `hmon_hitmon_do_hit`: the damage of what she strikes with.
    // C: uhitm.c hmon_hitmon_do_hit
    fn hmon_hitmon_do_hit(
        &mut self,
        hmd: &mut HitData,
        obj: Option<&WeaponObj>,
        mon: &Target,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(obj) = obj else {
            self.hmon_hitmon_barehands(hmd, mon);
            return;
        };
        // stone missile does not hurt xorn or earth elemental, but doesn't
        // pass all the way through and continue on to some further target
        if matches!(hmd.thrown, Hmon::Thrown | Hmon::Kicked)
            && stone_missile(obj.material, obj.class)
            && self.mdat(mon.id).is_some_and(passes_rocks)
        {
            self.stone_does_no_harm(mon.id, obj, events);
            hmd.doreturn = Some(true);
            return;
        }
        // remember obj's name since it might end up being destroyed and
        // we'll want to use it after that
        hmd.saved_oname = match obj.lit {
            false => self.cxname_observe(obj.id),
            true => self.bare_artifactname_observe(obj.id),
        };
        let weapon_class = matches!(obj.class, ItemClass::Weapon | ItemClass::Gem);
        if weapon_class || is_weptool(obj.class, obj.skill) {
            self.hmon_hitmon_weapon(hmd, obj, mon, events);
        } else if obj.class == ItemClass::Potion && hmd.thrown == Hmon::Melee {
            if self.hmon_hitmon_potion(mon.id, obj, events) {
                hmd.doreturn = Some(false); // killed
            }
            // in case potion effect causes transformation
            let shade = self.weapon_target(mon.id).shade;
            (hmd.hittxt, hmd.dmg) = (true, i32::from(!shade));
        } else if mon.shade && !Self::shade_aware(obj) {
            hmd.dmg = 0;
        } else {
            self.hmon_hitmon_misc_obj(hmd, obj, mon, events);
        }
    }

    /// C `hit(mshot_xname(obj), mon, " but does no harm.")` and its `wakeup`.
    // C: part of uhitm.c hmon_hitmon_do_hit
    fn stone_does_no_harm(&mut self, mon: ActorId, obj: &WeaponObj, events: &mut Vec<GameEvent>) {
        let shot = self.mshot_ordinal(obj.id);
        let name = self.obj_name_observe(obj.id);
        let (who, l) = (self.hit_target(mon), self.locale);
        let harm = Messages::stone_does_no_harm(l);
        say(
            events,
            &Messages::missile_hits(name.obj(), shot, &who, harm, l),
        );
        self.wakeup(mon, true, events);
    }

    /// The ring, Str and skill bonuses of a hit, and its practice: every
    /// hit that gets a bonus takes `u.udaminc` (the rings of increase
    /// damage) whole; each of two hits gets 3/4 of the Str bonus, a
    /// two-handed melee hit 3/2, and fired ammunition none.
    // C: uhitm.c hmon_hitmon_dmg_recalc
    fn hmon_hitmon_dmg_recalc(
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
                let wtype = if hmd.thrown != Hmon::Melee {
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
}
