//! The hero zaps herself (zap.c `zapyourself`).

use nethacked_arena::ItemId;
use nethacked_data::attack_tables::EXPL_FIERY;
use nethacked_data::mondata::{is_demon, nonliving};
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::{DamageType, ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_i18n::{Messages, Sense};
use nethacked_types::{Buc, ItemClass};

use crate::attributes::Attr;
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::identify::{is_box, is_container};
use crate::monmove::lined::{M_SEEN_COLD, M_SEEN_ELEC, M_SEEN_FIRE, M_SEEN_MAGR, M_SEEN_SLEEP};
use crate::ray::c_oclass;
use crate::world::{say, KillerFormat, SimulationWorld};

/// C `AD_FIRE`, `AD_COLD`, `AD_ELEC` (monattk.h), as `ugolemeffects` takes them.
const AD_FIRE: i32 = 2;
const AD_COLD: i32 = 3;
const AD_ELEC: i32 = 6;

/// C's `damage` and `learn_it`.
type Effect = (i32, bool);

impl SimulationWorld {
    /// C `zapyourself(obj, ordinary)`: the damage she takes, not dealt yet;
    /// not `ordinary` for a wand that she breaks.
    // C: zap.c zapyourself
    pub(crate) fn zapyourself(
        &mut self,
        obj: ItemId,
        ordinary: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let Some(otyp) = self.otyp(obj) else {
            return 0;
        };
        let (damage, learn_it) = match otyp {
            K::WAN_STRIKING | K::SPE_FORCE_BOLT => self.bash_self(obj, ordinary, events),
            K::WAN_LIGHTNING => self.shock_self(events),
            K::SPE_FIREBALL => {
                say(events, Messages::fireball_on_yourself(self.locale));
                let (at, dam) = (self.hero_coord(), self.d(6, 6) as i32);
                let olet = c_oclass(ItemClass::Wand);
                self.explode(at, 11, dam, olet, EXPL_FIERY, events);
                (0, false)
            }
            K::WAN_FIRE | K::FIRE_HORN => self.burn_or_chill_self(false, events),
            K::WAN_COLD | K::SPE_CONE_OF_COLD | K::FROST_HORN => {
                self.burn_or_chill_self(true, events)
            }
            K::WAN_MAGIC_MISSILE | K::SPE_MAGIC_MISSILE => {
                let resists = self.antimagic();
                let damage = if resists { 0 } else { self.d(4, 6) as i32 };
                say(events, Messages::missiles_at_yourself(resists, self.locale));
                self.seen_to_resist(M_SEEN_MAGR, resists);
                (damage, true)
            }
            K::WAN_SLEEP | K::SPE_SLEEP => self.sleep_self(ordinary, events),
            K::WAN_DEATH | K::SPE_FINGER_OF_DEATH => {
                (0, self.irradiate_self(otyp == K::WAN_DEATH, events))
            }
            K::SPE_HEALING | K::SPE_EXTRA_HEALING => self.heal_self(obj, otyp, events),
            K::WAN_LIGHT | K::EXPENSIVE_CAMERA => self.dazzle_self(obj, otyp, ordinary, events),
            _ => (0, self.change_self(obj, otyp, events)),
        };
        // C does not come back from the hero's death
        if learn_it && self.ending.game.is_none() {
            self.learnwand(obj);
        }
        damage
    }

    /// `zapyourself` with what does no damage: whether the wand is learned.
    // not modelled: ustatusline of probing (M8)
    // C: part of zap.c zapyourself
    fn change_self(&mut self, obj: ItemId, otyp: K, events: &mut Vec<GameEvent>) -> bool {
        match otyp {
            K::WAN_POLYMORPH | K::SPE_POLYMORPH => {
                let changes = !self.unchanging();
                if changes {
                    self.polyself(0, events); // POLY_NOFLAGS
                }
                changes
            }
            K::WAN_CANCELLATION | K::SPE_CANCELLATION => {
                self.cancel_monst(self.player_id, obj, true, true, true, events);
                false
            }
            K::SPE_DRAIN_LIFE => {
                let drains = !self.drain_resistance();
                if drains {
                    self.losexp(Some("life drainage"), events);
                }
                drains
            }
            K::WAN_MAKE_INVISIBLE => self.vanish_self(events),
            K::WAN_SPEED_MONSTER => {
                // no longer gives intrinsic, but gives very fast speed instead
                let turns = self.rn1(25, 50);
                self.speed_up(turns, events);
                true
            }
            K::WAN_SLOW_MONSTER | K::SPE_SLOW_MONSTER => {
                let fast = self.uprop(Prop::Fast).intrinsic != 0;
                if fast {
                    self.u_slow_down(events);
                }
                fast
            }
            K::WAN_TELEPORTATION | K::SPE_TELEPORT_AWAY => self.teleport_self(events),
            K::WAN_UNDEAD_TURNING | K::SPE_TURN_UNDEAD => {
                self.unturn_you(events);
                true
            }
            K::WAN_OPENING | K::SPE_KNOCK => self.open_self(obj, events),
            K::WAN_LOCKING | K::SPE_WIZARD_LOCK => {
                let mut learn_it = false;
                // invent is hit iff no trap triggered
                if self.plight.utrap != 0
                    || !self.closeholdingtrap(self.player_id, &mut learn_it, events)
                {
                    self.boxlock_invent(obj, events);
                }
                learn_it
            }
            K::WAN_PROBING => {
                self.probe_objchain(&self.invent());
                true
            }
            K::SPE_STONE_TO_FLESH => self.flesh_self(obj, events),
            _ => false, // digging, detect unseen, nothing
        }
    }

    /// C `monstseesu` of a hero who resists, `monstunseesu` of one who does not.
    fn seen_to_resist(&mut self, seen: u32, resists: bool) {
        match resists {
            true => self.monstseesu(seen),
            false => self.monstunseesu(seen),
        }
    }

    /// `zapyourself` with striking.
    // not modelled: shieldeff (M8)
    // C: part of zap.c zapyourself
    fn bash_self(&mut self, obj: ItemId, ordinary: bool, events: &mut Vec<GameEvent>) -> Effect {
        if self.antimagic() {
            say(events, Messages::boing(self.locale));
            self.monstseesu(M_SEEN_MAGR);
            return (0, true);
        }
        let damage = if ordinary {
            say(events, Messages::bash_yourself(self.locale));
            self.d(2, 12)
        } else {
            let spe = i32::from(self.arena.items[obj].enchantment);
            self.d((1 + spe).max(0) as u32, 6)
        };
        self.exercise(Attr::Str, false, events);
        self.monstunseesu(M_SEEN_MAGR);
        (damage as i32, true)
    }

    /// `zapyourself` with lightning.
    // C: part of zap.c zapyourself
    fn shock_self(&mut self, events: &mut Vec<GameEvent>) -> Effect {
        let orig_dmg = self.d(12, 6) as i32;
        let resists = self.shock_resistance();
        say(events, Messages::shock_yourself(resists, self.locale));
        if resists {
            self.monstseesu(M_SEEN_ELEC);
            self.ugolemeffects(AD_ELEC, orig_dmg, events);
        } else {
            self.exercise(Attr::Con, false, events);
            self.monstunseesu(M_SEEN_ELEC);
        }
        self.destroy_items(self.player_id, DamageType::Elec, orig_dmg, events);
        let turns = i64::from(self.rnd(100));
        self.flashburn(turns, true, events);
        (if resists { 0 } else { orig_dmg }, true)
    }

    /// `zapyourself` with fire or cold, a horn's too.
    // C: part of zap.c zapyourself
    fn burn_or_chill_self(&mut self, cold: bool, events: &mut Vec<GameEvent>) -> Effect {
        let me = self.player_id;
        let orig_dmg = self.d(12, 6) as i32;
        let (resists, seen, kind) = match cold {
            true => (self.cold_resistance(), M_SEEN_COLD, DamageType::Cold),
            false => (self.fire_resistance(), M_SEEN_FIRE, DamageType::Fire),
        };
        let feels = Messages::you_sense(Sense::Feel, self.unaware(), false, self.locale);
        let line = Messages::horn_on_herself(cold, resists, feels, self.locale);
        say(events, &line);
        self.seen_to_resist(seen, resists);
        if resists {
            self.ugolemeffects(if cold { AD_COLD } else { AD_FIRE }, orig_dmg, events);
        }
        if !cold {
            self.burn_away_slime(events);
            self.burnarmor(me, events);
        }
        self.destroy_items(me, kind, orig_dmg, events);
        if !cold {
            let chain = self.invent();
            self.ignite_items(&chain, events);
        }
        (if resists { 0 } else { orig_dmg }, true)
    }

    /// `zapyourself` with sleep.
    // C: part of zap.c zapyourself
    fn sleep_self(&mut self, ordinary: bool, events: &mut Vec<GameEvent>) -> Effect {
        let resists = self.sleep_resistance();
        if resists {
            say(events, Messages::dont_feel_sleepy(self.locale));
        } else {
            say(events, Messages::sleep_hits_you(ordinary, self.locale));
        }
        self.seen_to_resist(M_SEEN_SLEEP, resists);
        if !resists {
            let turns = self.rnd(50);
            self.fall_asleep(turns, true, events);
        }
        (0, true)
    }

    /// `zapyourself` with death; whether the wand is learned.
    // C: part of zap.c zapyourself
    fn irradiate_self(&mut self, wand: bool, events: &mut Vec<GameEvent>) -> bool {
        if (self.youmonst_data()).is_some_and(|d| nonliving(d) || is_demon(d)) {
            say(events, Messages::no_deader(wand, self.locale));
            return false;
        }
        for line in Messages::irradiate_yourself(self.locale) {
            say(events, line);
        }
        let killer = Killer {
            format: KillerFormat::NoKillerPrefix,
            name: format!("shot {}self with a death ray", self.uhim()),
        };
        // they might survive with an amulet of life saving
        events.extend(self.end_game(EndHow::Died, killer));
        true
    }

    /// `zapyourself` with the healing spells.
    // C: part of zap.c zapyourself
    fn heal_self(&mut self, obj: ItemId, otyp: K, events: &mut Vec<GameEvent>) -> Effect {
        let extra = otyp == K::SPE_EXTRA_HEALING;
        let nhp = self.d(6, if extra { 8 } else { 4 }) as i32;
        let cureblind = extra || self.arena.items[obj].buc == Buc::Blessed;
        self.healup(nhp, 0, false, cureblind, events);
        let line = Messages::feel_better_by_spell(self.you_feel(), extra, self.locale);
        say(events, &line);
        (0, true)
    }

    /// `zapyourself` with a camera or a broken wand of light.
    // C: part of zap.c zapyourself
    fn dazzle_self(
        &mut self,
        obj: ItemId,
        otyp: K,
        ordinary: bool,
        events: &mut Vec<GameEvent>,
    ) -> Effect {
        let spe = i32::from(self.arena.items[obj].enchantment).max(0) as u32;
        let dice = match otyp {
            K::WAN_LIGHT => self.d(spe, 25) as i32,
            _ => 0,
        };
        let amt = if dice == 0 { 5 } else { dice };
        let damage = self.lightdamage(obj, ordinary, amt, events);
        let turns = damage + self.rnd(25) as i32;
        (0, self.flashburn(i64::from(turns), false, events))
    }

    /// `zapyourself` with make invisible; whether the wand is learned.
    // C: part of zap.c zapyourself
    fn vanish_self(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let blocked = self.uprop(Prop::Invis).blocked != 0;
        // have to test before changing HInvis
        let msg = !self.invis() && !self.blind() && !blocked;
        let wrapping = |c: &ItemId| self.otyp(*c) == Some(K::MUMMY_WRAPPING);
        if let Some(uarmc) = self.worn.uarmc.filter(wrapping).filter(|_| blocked) {
            let cloak = self.yname_observe(uarmc);
            let line = Messages::itchy_under(self.you_feel(), &cloak, self.locale);
            say(events, &line);
            return false;
        }
        let turns = self.rn1(15, 31);
        self.incr_itimeout(Prop::Invis, turns);
        if msg {
            self.self_invis_message(events);
        }
        msg
    }

    /// `zapyourself` with teleportation; whether the wand is learned.
    // C: part of zap.c zapyourself
    fn teleport_self(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let from = self.hero_coord();
        self.tele(events);
        let far = crate::props::effects::dist2(from, self.hero_coord()) >= 16;
        let stunned = self.uprop(Prop::Stunned).intrinsic & TIMEOUT != 0;
        // same criteria as when mounted (zap_steed)
        (self.teleport_control() && !stunned) || !self.couldsee(from) || far
    }

    /// `zapyourself` with opening; whether the wand is learned.
    // C: part of zap.c zapyourself
    fn open_self(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let mut learn_it = false;
        if self.plight.ustuck.is_some() {
            // releases holder's grasp from the hero or hero's from holdee
            self.release_hold(events);
            learn_it = true;
        }
        if self.punished() {
            learn_it = true;
            self.unpunish(events);
        }
        let me = self.player_id;
        // invent is hit iff hero doesn't escape from a trap
        if self.plight.utrap == 0 || !self.openholdingtrap(me, &mut learn_it, events) {
            self.boxlock_invent(obj, events);
            // trigger previously escaped trapdoor
            self.openfallingtrap(me, true, &mut learn_it, events);
        }
        learn_it
    }

    /// C `boxlock_invent(obj)`: (un)locks the boxes she carries.
    // C: zap.c boxlock_invent
    fn boxlock_invent(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        for otmp in self.invent() {
            if self.otyp(otmp).is_some_and(is_box) {
                self.boxlock(otmp, obj, events);
            }
        }
    }

    /// C `probe_objchain(otmp)`: she has seen each object of the chain.
    // C: zap.c probe_objchain
    pub(super) fn probe_objchain(&mut self, chain: &[ItemId]) {
        for &otmp in chain {
            self.observe_object(otmp); // treat as "seen"
            let otyp = self.otyp(otmp);
            if otyp.is_some_and(is_container) || otyp == Some(K::STATUE) {
                let cat = self.is_schroedingers_box(otmp);
                let state = &mut self.arena.items[otmp].obj;
                state.lknown = true;
                state.cknown |= !cat;
            } else if otyp == Some(K::TIN) {
                self.arena.items[otmp].obj.known = true;
            }
        }
    }

    /// `zapyourself` with stone to flesh; whether the spell is learned.
    // C: part of zap.c zapyourself
    fn flesh_self(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let mut learn_it = false;
        if self
            .youmonst_data()
            .is_some_and(|d| d.id == Some(M::STONE_GOLEM))
        {
            learn_it = true;
            if let Some(flesh) = self.species_index(M::FLESH_GOLEM) {
                self.polymon(flesh as i32, events);
            }
        }
        if self.stoned_left() != 0 {
            learn_it = true;
            self.fix_petrification(events); // saved!
        }
        // but at a cost..
        for otmp in self.invent() {
            if self.arena.items.contains_key(otmp) && self.bhito(otmp, obj, events) != 0 {
                learn_it = true;
            }
        }
        self.merge_invent(events);
        learn_it
    }

    /// `zapyourself`'s "highly paranoid merge": restarts from the beginning
    /// until nothing merges; worn items don't.
    // C: part of zap.c zapyourself
    fn merge_invent(&mut self, events: &mut Vec<GameEvent>) {
        'again: loop {
            let invent = self.invent();
            for (i, &otmp) in invent.iter().enumerate() {
                if self.owornmask(otmp) != WornMask::default() {
                    continue;
                }
                for &onxt in &invent[i + 1..] {
                    if self.merged(otmp, onxt, events) {
                        continue 'again;
                    }
                }
            }
            return;
        }
    }
}
