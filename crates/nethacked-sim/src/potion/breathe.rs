//! Vapors that are inhaled or get in the hero's eyes (C `potionbreathe`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{mondata, ItemKindId as K, MonsterSpeciesId as M, Prop, RoleId};
use nethacked_i18n::{Messages, PotionLine};
use nethacked_types::Buc;

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::helpless::MultiReason;
use crate::monmove::lined::M_SEEN_SLEEP;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `!breathless(youmonst.data) || haseyes(youmonst.data)`: the hero can
    /// take in a vapor.
    pub(crate) fn takes_vapors(&self) -> bool {
        !self.hero_breathless() || self.youmonst_data().is_none_or(mondata::haseyes)
    }

    /// C `breathless(youmonst.data)`: the form alone, no amulet.
    pub(crate) fn hero_breathless(&self) -> bool {
        self.youmonst_data().is_some_and(mondata::breathless)
    }

    /// "Your eyes sting!" or "Your eyes water."
    pub(crate) fn eyes_smart(&self, sting: bool, events: &mut Vec<GameEvent>) {
        let eye = self.body_part(self.player_id, Part::Eye);
        let one = self
            .youmonst_data()
            .is_some_and(|d| mondata::eyecount(d) == 1);
        say(events, &Messages::eyes_smart(eye, one, sting, self.locale));
    }

    /// C `potionbreathe(obj)`: the vapors of the potion `obj`, which the
    /// caller uses up.
    // not modelled: obj->in_use, which keeps you_were() from dropping a
    // wielded potion (C1)
    // C: potion.c potionbreathe
    pub(crate) fn potionbreathe(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let Some(otyp) = self.otyp(obj) else {
            return;
        };
        let buc = self.arena.items[obj].buc;
        // wearing a wet towel protects both eyes and breathing, even when the
        // breath effect might be beneficial
        let kn = if self.half_gas_damage() {
            say(events, PotionLine::VaporPasses.text(self.locale));
            false
        } else {
            self.breathe_effect(otyp, buc, events)
        };
        // no obfree(): that is the caller's
        if self.arena.items.get(obj).is_some_and(|o| o.obj.dknown) {
            if kn {
                self.makeknown(otyp);
            } else {
                self.trycall(obj);
            }
        }
    }

    /// What the vapors of a potion `otyp` do to her; whether they tell her
    /// what it was.
    // C: part of `potionbreathe` (potion.c)
    fn breathe_effect(&mut self, otyp: K, buc: Buc, events: &mut Vec<GameEvent>) -> bool {
        let line = |w: &Self, events: &mut Vec<GameEvent>, line: PotionLine| {
            say(events, line.text(w.locale));
        };
        let mut kn = false;
        match otyp {
            K::POT_RESTORE_ABILITY | K::POT_GAIN_ABILITY => self.breathe_ability(buc, events),
            K::POT_FULL_HEALING | K::POT_EXTRA_HEALING | K::POT_HEALING => {
                self.breathe_healing(otyp, buc, events);
            }
            K::POT_SICKNESS => self.breathe_sickness(events),
            K::POT_HALLUCINATION => line(self, events, PotionLine::MomentaryVision),
            K::POT_CONFUSION | K::POT_BOOZE => {
                let old = self.hero.afflictions.transient.confused;
                if old == 0 {
                    line(self, events, PotionLine::Dizzy);
                }
                let more = self.rnd(5);
                self.make_confused(old + more, false, events);
            }
            K::POT_INVISIBILITY if !self.blind() && !self.invis() => {
                kn = true;
                let see = if self.see_invisible() {
                    PotionLine::SeeThroughYourself
                } else {
                    PotionLine::CouldNotSeeYourself
                };
                line(self, events, see);
            }
            K::POT_PARALYSIS | K::POT_SLEEPING => {
                kn = true;
                self.breathe_holds(otyp, events);
            }
            K::POT_SPEED => {
                if !self.fast() {
                    line(self, events, PotionLine::KneesFlexible);
                }
                let more = self.rnd(5) as i32;
                self.incr_itimeout(Prop::Fast, more);
                self.exercise(Attr::Dex, true, events);
            }
            K::POT_BLINDNESS => kn = self.breathe_blindness(events),
            K::POT_WATER => self.breathe_water(buc, events),
            K::POT_ACID | K::POT_POLYMORPH => self.exercise(Attr::Con, false, events),
            _ => {}
        }
        kn
    }

    /// Restore or gain ability: one ability below its maximum rises, from a
    /// random start; each one when blessed.
    // C: potion.c potionbreathe
    fn breathe_ability(&mut self, buc: Buc, events: &mut Vec<GameEvent>) {
        if buc == Buc::Cursed {
            if !self.hero_breathless() {
                say(events, PotionLine::SmellsTerrible.text(self.locale));
            } else if self.youmonst_data().is_none_or(mondata::haseyes) {
                self.eyes_smart(true, events);
            }
            return;
        }
        let mut i = self.rn2(6) as usize; // start at a random point
        for _ in 0..6 {
            if self.progress.attr_base[i] < self.progress.attr_max[i] {
                self.progress.attr_base[i] += 1;
                // only first found if not blessed
                if buc != Buc::Blessed {
                    break;
                }
            }
            i = (i + 1) % 6;
        }
    }

    /// The healing potions: a point of HP for each grade up to this one, of
    /// the form and of the hero.
    // C: potion.c potionbreathe
    fn breathe_healing(&mut self, otyp: K, buc: Buc, events: &mut Vec<GameEvent>) {
        let (grades, cureblind) = match otyp {
            K::POT_FULL_HEALING => (3, true),
            K::POT_EXTRA_HEALING => (2, buc != Buc::Cursed),
            _ => (1, buc == Buc::Blessed),
        };
        for _ in 0..grades {
            let (mh, mhmax) = self.form_hp();
            if self.hero.upolyd() && mh < mhmax {
                self.set_form_hp(mh + 1, mhmax);
            }
            let (hp, max) = self.uhp();
            if hp < max {
                self.set_uhp(hp + 1, max);
            }
        }
        if cureblind {
            let talk = self.plight.ucreamed == 0;
            self.make_blinded(0, talk, events);
            self.make_deaf(0, true, events);
        }
        self.exercise(Attr::Con, true, events);
    }

    /// Sickness: five points, but it cannot kill, nor harm a Healer.
    // C: potion.c potionbreathe
    fn breathe_sickness(&mut self, events: &mut Vec<GameEvent>) {
        if self.role_is(RoleId::Healer) {
            return;
        }
        let less = |hp: i32| if hp <= 5 { 1 } else { hp - 5 };
        if self.hero.upolyd() {
            let (mh, mhmax) = self.form_hp();
            self.set_form_hp(less(mh), mhmax);
        } else {
            let (hp, max) = self.uhp();
            self.set_uhp(less(hp), max);
        }
        self.exercise(Attr::Con, false, events);
    }

    /// Paralysis and sleep: helpless for up to five turns.
    // C: potion.c potionbreathe
    fn breathe_holds(&mut self, otyp: K, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let sleeps = otyp == K::POT_SLEEPING;
        if self.free_action() || (sleeps && self.sleep_resistance()) {
            if sleeps {
                say(events, Messages::you_yawn(loc));
                self.monstseesu(M_SEEN_SLEEP);
            } else {
                say(events, Messages::you_stiffen(loc));
            }
            return;
        }
        let (line, why) = if sleeps {
            (PotionLine::RatherTired, MultiReason::SleepingOffADraught)
        } else {
            (PotionLine::SeemsToHold, MultiReason::FrozenByAPotion)
        };
        say(events, line.text(loc));
        let turns = self.rnd(5);
        self.nomul_wake(turns, true);
        self.moveloop.multi_reason = Some(why);
        self.exercise(Attr::Dex, false, events);
    }

    /// Blindness for up to five turns; whether the hero saw it come.
    // C: potion.c potionbreathe
    fn breathe_blindness(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let kn = !self.blind() && !self.unaware();
        if kn {
            say(events, PotionLine::GetsDark.text(self.locale));
        }
        let more = self.rnd(5);
        let xtime = self.hero.afflictions.transient.blinded + more;
        self.make_blinded(xtime, false, events);
        if !self.blind() && !self.unaware() {
            say(events, Messages::vision_quickly_clears(self.locale));
        }
        kn
    }

    /// Water: a gremlin divides; the vapor of holy or unholy water makes a
    /// lycanthrope change, but cures nothing.
    // C: potion.c potionbreathe
    fn breathe_water(&mut self, buc: Buc, events: &mut Vec<GameEvent>) {
        let form = self.youmonst_data().and_then(|d| d.id);
        if form == Some(M::GREMLIN) {
            self.split_hero(None, events);
        } else if let Some(were) = self.plight.ulycn {
            let as_beast = self.form_of(self.player_id) == Some(were);
            if buc == Buc::Blessed && as_beast {
                self.you_unwere(false, events);
            } else if buc == Buc::Cursed && !self.hero.upolyd() {
                self.you_were(events);
            }
        }
    }

    /// C `split_mon(&youmonst, mtmp)`: the hero in a gremlin's form divides,
    /// or in a mold's that the heat of `heater` fed; the clone, if any, takes
    /// half of her maximum.
    // C: potion.c split_mon
    pub(crate) fn split_hero(
        &mut self,
        heater: Option<ActorId>,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let (mh, mhmax) = self.form_hp();
        self.set_form_hp(mh.min(mhmax), mhmax); // sanity precaution
        if mh.min(mhmax) <= 1 {
            return None;
        }
        let clone = self.cloneu(events)?;
        let (mh, mhmax) = self.form_hp(); // cloneu took half of u.mh
        let half = mhmax / 2;
        self.arena.actors[clone].max_hp = half as u32;
        self.set_form_hp(mh, mhmax - half);
        let by = heater.map(|m| self.monster_view(m));
        say(events, &Messages::you_multiply(by.as_ref(), self.locale));
        Some(clone)
    }
}
