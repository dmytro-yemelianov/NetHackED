//! What a potion does to the monster it breaks on (C `potionhit`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{mondata, ItemClass, ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_i18n::{Messages, PotionOnMon};
use nethacked_types::{Buc, DamageType};

use crate::afflict::NOTELL;
use crate::events::GameEvent;
use crate::mdeath::KilledHow;
use crate::monmove::resist::dmgtype;
use crate::ray::c_oclass;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The effect of the potion `obj` on `mon`, whom it angers when
    /// `your_fault`, but for the kinds that help.
    // C: potion.c potionhit
    pub(super) fn potion_on_monster(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        your_fault: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(otyp) = self.otyp(obj) else {
            return;
        };
        let buc = self.arena.items[obj].buc;
        let angermon = self.potion_works_on_mon((mon, obj), (otyp, buc), your_fault, events);
        // the target might have been killed
        if !self.deadmonster(mon) && self.ending.game.is_none() {
            if angermon {
                self.wakeup(mon, true, events);
            } else {
                self.arena.actors[mon].mon.msleeping = false;
            }
        }
    }

    /// The effect of the potion by its kind; whether it angers the monster.
    // C: part of `potionhit` (potion.c)
    fn potion_works_on_mon(
        &mut self,
        (mon, obj): (ActorId, ItemId),
        (otyp, buc): (K, Buc),
        your_fault: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let mut angermon = your_fault;
        match otyp {
            K::POT_FULL_HEALING
            | K::POT_EXTRA_HEALING
            | K::POT_HEALING
            | K::POT_RESTORE_ABILITY
            | K::POT_GAIN_ABILITY
            | K::POT_SICKNESS => {
                if self.potion_heals_mon(mon, otyp, buc, events) {
                    angermon = false;
                }
            }
            K::POT_CONFUSION | K::POT_BOOZE => {
                if !self.resists_potion(mon, events) {
                    self.arena.actors[mon].mon.mconf = true;
                }
            }
            K::POT_INVISIBILITY => {
                angermon = self.arena.actors[mon].mon.minvis && buc == Buc::Cursed;
                self.potion_hides_mon(mon, buc == Buc::Cursed, events);
            }
            K::POT_SLEEPING => {
                // wakeup() doesn't rouse victims of temporary sleep
                let amt = self.rnd(12) as i32;
                if self.sleep_monst(mon, amt, c_oclass(ItemClass::Potion), events) {
                    self.say_potion_on_mon(mon, PotionOnMon::FallsAsleep, events);
                    self.slept_monst(mon, events);
                }
            }
            K::POT_PARALYSIS if self.arena.actors[mon].mon.mcanmove => {
                let amt = self.rnd(25) as i32;
                self.paralyze_monst(mon, amt);
            }
            K::POT_SPEED => {
                angermon = false;
                self.mon_adjust_speed(mon, 1, Some(obj), events);
            }
            K::POT_BLINDNESS => self.potion_blinds_mon(mon, events),
            K::POT_WATER => angermon &= self.water_on_mon(mon, buc, events),
            K::POT_OIL if self.arena.items[obj].obj.lamplit => {
                self.explode_oil(obj, self.arena.actors[mon].coord, events);
            }
            K::POT_ACID => self.acid_on_mon(mon, buc, your_fault, events),
            // W1 ports the polymorph of bhitm
            K::POT_POLYMORPH => self.bhitm(mon, obj, events),
            _ => {}
        }
        angermon
    }

    /// C `resist(mon, POTION_CLASS, 0, NOTELL)`.
    fn resists_potion(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        self.resist(mon, c_oclass(ItemClass::Potion), 0, NOTELL, events)
    }

    fn say_potion_on_mon(&self, mon: ActorId, what: PotionOnMon, events: &mut Vec<GameEvent>) {
        let view = self.monster_view(mon);
        say(events, &Messages::potion_on_mon(&view, what, self.locale));
    }

    /// The line of `mon` that the hero has to see.
    fn say_if_seen(&self, mon: ActorId, what: PotionOnMon, events: &mut Vec<GameEvent>) {
        if self.canseemon(&self.arena.actors[mon]) {
            self.say_potion_on_mon(mon, what, events);
        }
    }

    /// The healing potions, those of ability and sickness: to Pestilence the
    /// one is the other. Whether it healed `mon`.
    // C: potion.c potionhit
    fn potion_heals_mon(
        &mut self,
        mon: ActorId,
        otyp: K,
        buc: Buc,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let pestilence = self.mdat(mon).and_then(|d| d.id) == Some(M::PESTILENCE);
        let sickness = otyp == K::POT_SICKNESS;
        let healing = matches!(
            otyp,
            K::POT_FULL_HEALING | K::POT_EXTRA_HEALING | K::POT_HEALING
        );
        if (sickness && !pestilence) || (healing && pestilence) {
            let immune = |d| self.mdat(mon).is_some_and(|ptr| dmgtype(ptr, d));
            if sickness
                && (immune(DamageType::Disease)
                    || immune(DamageType::Pestilence)
                    || self.mon_resists_elem(mon, Prop::PoisonRes))
            {
                self.say_if_seen(mon, PotionOnMon::Unharmed, events);
            } else if self.arena.actors[mon].hp > 2 {
                self.arena.actors[mon].hp /= 2;
                self.say_if_seen(mon, PotionOnMon::RatherIll, events);
            }
            return false;
        }
        let cureblind = match otyp {
            K::POT_FULL_HEALING => true,
            K::POT_EXTRA_HEALING => buc != Buc::Cursed,
            K::POT_HEALING => buc == Buc::Blessed,
            _ => false,
        };
        // do_healing:
        let m = &self.arena.actors[mon];
        let (hp, max) = (m.hp, m.max_hp);
        if hp < max {
            self.healmon(mon, max as i32, 0);
            self.say_if_seen(mon, PotionOnMon::SoundAndHale, events);
        }
        if cureblind {
            self.mcureblindness(mon, events);
        }
        true
    }
    /// Invisibility, which a cursed potion takes back.
    // C: potion.c potionhit
    fn potion_hides_mon(&mut self, mon: ActorId, cursed: bool, events: &mut Vec<GameEvent>) {
        let sawit = self.canspotmon(&self.arena.actors[mon]);
        self.mon_set_minvis(mon, cursed);
        let sees = self.canspotmon(&self.arena.actors[mon]);
        let at = self.arena.actors[mon].coord;
        if sawit && !sees {
            if self.cansee(at) {
                self.map_invisible(at);
            }
        } else if sawit && cursed {
            self.say_potion_on_mon(mon, PotionOnMon::Transparent, events);
        } else if !sawit && sees {
            self.say_potion_on_mon(mon, PotionOnMon::Appears, events);
        }
    }

    // not modelled: mon_perma_blind, the eyes a monster lost for good (M8)
    // C: potion.c potionhit
    fn potion_blinds_mon(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if !self.mon_is(mon, mondata::haseyes) {
            return;
        }
        let mut btmp = 64 + self.rn2(32);
        // C leaves the order of `rn2(32) * !resist()` to the compiler
        let more = self.rn2(32);
        if !self.resists_potion(mon, events) {
            btmp += more;
        }
        let m = &mut self.arena.actors[mon].mon;
        m.mblinded = (btmp + u32::from(m.mblinded)).min(127) as u8;
        m.mcansee = false;
    }

    /// "The ghoul writhes in pain!", or a shriek, which wakes who is near.
    // C: potion.c potionhit
    fn mon_in_pain(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.mon_is(mon, mondata::is_silent) {
            self.say_potion_on_mon(mon, PotionOnMon::Writhes, events);
            return;
        }
        self.say_potion_on_mon(mon, PotionOnMon::Shrieks, events);
        let level = self.mdat(mon).map_or(0, |d| d.level) as i32;
        let at = self.arena.actors[mon].coord;
        self.wake_nearto(at, level * 10, events);
    }

    /// Water on `mon`: holy and unholy water on the undead, demons and
    /// shapeshifters, any water on a gremlin and an iron golem. Whether it
    /// may anger `mon`.
    // C: potion.c potionhit
    fn water_on_mon(&mut self, mon: ActorId, buc: Buc, events: &mut Vec<GameEvent>) -> bool {
        let were = self.mon_is(mon, mondata::is_were);
        let id = self.mdat(mon).and_then(|d| d.id);
        if self.mon_hates_blessings(mon) || were || self.is_vampshifter(mon) {
            let human = self.mon_is(mon, mondata::is_human);
            if buc == Buc::Blessed {
                self.mon_in_pain(mon, events);
                let dmg = self.d(2, 6);
                self.hurt_by_potion(mon, dmg);
                if self.deadmonster(mon) {
                    self.killed(mon, events); // should only be by you
                } else if were && !human {
                    self.new_were(mon, events); // revert to human
                }
            } else if buc == Buc::Cursed {
                self.say_if_seen(mon, PotionOnMon::Healthier, events);
                let amt = self.d(2, 6) as i32;
                self.healmon(mon, amt, 0);
                if were && human && !self.protection_from_shape_changers() {
                    self.new_were(mon, events); // transform into beast
                }
                return false;
            }
        } else if id == Some(M::GREMLIN) {
            let mon_moving = self.attack.mon_moving;
            self.split_mon(mon, mon_moving, events);
            return false;
        } else if id == Some(M::IRON_GOLEM) {
            if self.canseemon(&self.arena.actors[mon]) {
                let view = self.monster_view(mon);
                say(events, &Messages::mon_rusts(&view, self.locale));
            }
            let dmg = self.d(1, 6);
            self.hurt_by_potion(mon, dmg);
            if self.deadmonster(mon) {
                self.killed(mon, events); // should only be by you
            }
        }
        true
    }

    // C: potion.c potionhit
    fn acid_on_mon(
        &mut self,
        mon: ActorId,
        buc: Buc,
        your_fault: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if self.mon_resists_elem(mon, Prop::AcidRes) || self.resists_potion(mon, events) {
            return;
        }
        self.mon_in_pain(mon, events);
        let dmg = self.acid_dmg(buc) as u32;
        self.hurt_by_potion(mon, dmg);
        if self.deadmonster(mon) {
            if your_fault {
                self.killed(mon, events);
            } else {
                let how = KilledHow::Attack(DamageType::Acid);
                self.monkilled(mon, Some(""), how, events);
            }
        }
    }

    /// C `mon->mhp -= dmg`.
    fn hurt_by_potion(&mut self, mon: ActorId, dmg: u32) {
        let m = &mut self.arena.actors[mon];
        m.hp = m.hp.saturating_sub(dmg);
    }
}
