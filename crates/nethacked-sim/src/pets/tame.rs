//! Pets tamed, made wary and abused (P1; C dog.c `tamedog`, `wary_dog`,
//! `abuse_dog`).

use nethacked_arena::{ActorId, ItemId, MCoord};
use nethacked_data::mflags::M3_WANTSARTI;
use nethacked_data::mondata::{haseyes, is_covetous, is_demon, is_human};
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::Messages;
use nethacked_types::{AttackType, Buc, ItemClass};

use crate::events::GameEvent;
use crate::mdeath::sticks;
use crate::mgear::species::attacktype;
use crate::mgear::NEED_HTH_WEAPON;
use crate::mon_types::DogFood;
use crate::steed::Dismount;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `tamedog(mon, item, givemsg)`: tame `mon`, with `item` if it was
    /// fed one (a scroll or a spellbook is the magic, not food). True when it
    /// is tame now, or caught and ate its food; a monster that is not tamed
    /// is still made peaceful and stops fleeing.
    // C: dog.c tamedog
    pub fn tamedog(
        &mut self,
        mon: ActorId,
        item: Option<ItemId>,
        givemsg: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let mut obj = item;
        let mut blessed_scroll = false;
        if let Some(o) = obj.filter(|o| {
            matches!(
                self.arena.items[*o].class,
                ItemClass::Scroll | ItemClass::Spellbook
            )
        }) {
            blessed_scroll = self.arena.items[o].buc == Buc::Blessed;
            obj = None; // the rest assumes that `obj` is food
        }
        let Some(givemsg) = self.calm_down((mon, obj), givemsg, events) else {
            return false;
        };
        if self.arena.actors[mon].tameness > 0 {
            if let Some(food) = obj {
                return self.catches_treat(mon, food, events);
            }
        }
        // maximum tameness is 20, only by eating; taming magic raises a low
        // tameness by 0 or 1, a blessed scroll by 2 more
        let tame = self.arena.actors[mon].tameness;
        if tame > 0 && tame < 10 {
            let mut tame = tame;
            if tame < self.rnd(10) {
                tame += 1;
            }
            if blessed_scroll {
                tame = (tame + 2).min(10);
            }
            self.set_mtame(mon, tame);
            return false; // didn't just get tamed
        }
        if self.refuses_to_be_tamed(mon, obj, events) {
            return false;
        }
        self.becomes_pet(mon, obj, givemsg, events)
    }

    /// The part of `tamedog` that makes it peaceful: a frozen one half as
    /// long, a sleeping one awake. `None` for one that is not even made
    /// peaceful: the Wizard, Medusa and the quest nemeses; else whether a
    /// line may still be given.
    // C: dog.c tamedog
    fn calm_down(
        &mut self,
        (mon, obj): (ActorId, Option<ItemId>),
        mut givemsg: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<bool> {
        let m = &mut self.arena.actors[mon].mon;
        // reduce timed sleep or paralysis, leaving mcanmove as it is
        m.mfrozen = m.mfrozen.div_ceil(2);
        if m.msleeping {
            // end indefinite sleep; the distance 1 limits it to `mon`
            let at = self.arena.actors[mon].coord;
            self.wake_nearto(at, 1, events);
        }
        let wantsarti = self.mdat(mon).is_some_and(|d| d.flags3 & M3_WANTSARTI != 0);
        let medusa = self.mdat(mon).and_then(|d| d.id) == Some(M::MEDUSA);
        if self.arena.actors[mon].mon.iswiz || medusa || wantsarti {
            return None;
        }
        // worst case, at least it'll be peaceful
        let m = &self.arena.actors[mon];
        if givemsg && !m.is_peaceful && self.canspotmon(m) {
            let view = self.monster_view(mon);
            let line = Messages::mon_seems_amiable(&view, self.hallucination(), self.locale);
            say(events, &line);
            givemsg = false; // no other line below
        }
        self.arena.actors[mon].is_peaceful = true;
        self.set_malign(mon);
        // a dog is wild by night at full moon, whatever it is fed
        let dog = |w: &Self| w.mdat(mon).is_some_and(|d| d.glyph == 'd');
        if self.full_moon_night() && self.rn2(6) != 0 && obj.is_some() && dog(self) {
            return None;
        }
        // if it cannot be tamed, at least it is no longer afraid
        self.arena.actors[mon].is_fleeing = false;
        self.arena.actors[mon].mon.mfleetim = 0;
        // a grabber lets go now, tame or not
        if self.plight.ustuck == Some(mon) {
            if self.plight.uswallow {
                self.expels(mon, self.monsndx(mon), true, events);
            } else if !self.youmonst_data().is_some_and(sticks) {
                self.unstuck(mon, events);
            }
        }
        Some(givemsg)
    }

    /// A tame one catches its food and eats it, if it is hungry for it
    /// (`dogfood` draws); false if it lets it fall.
    // C: dog.c tamedog
    fn catches_treat(&mut self, mon: ActorId, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let m = &self.arena.actors[mon];
        if !m.mon.mcanmove || m.mon.mconf || m.mon.meating != 0 {
            return false;
        }
        let hungrytime = m.mon.edog.as_ref().map_or(0, |e| e.hungrytime);
        let tasty = self.dogfood(mon, obj);
        let hungry = hungrytime <= self.scheduler.turn as i64;
        if tasty != DogFood::Dogfood && !(tasty <= DogFood::Accfood && hungry) {
            return false;
        }
        let at = self.arena.actors[mon].coord;
        if self.canseemon(&self.arena.actors[mon]) {
            let big_corpse = self.otyp(obj) == Some(nethacked_data::ItemKindId::CORPSE)
                && self.species_of(obj).map(|d| d.size) > self.mdat(mon).map(|d| d.size);
            let (view, what) = (self.monster_view(mon), self.the_xname(obj));
            say(
                events,
                &Messages::mon_catches(&view, &what, big_corpse, self.locale),
            );
        } else if self.cansee(at) {
            let stops = self.tobjnam_observe(obj, Some(Messages::stop_verb(self.locale)));
            say(events, &Messages::obj_stops(&stops));
        }
        // dog_eat expects a floor object
        self.place_object_with(obj, at, events);
        // eating might have killed it, which does not matter here: the object
        // is gone
        self.dog_eat(mon, obj, at, false, false, events); // the hero's food
        true
    }

    /// Those that cannot be tamed: a shopkeeper is pacified only, and the
    /// helpless, the guards, priests and minions, those that covet, humans,
    /// demons for a hero who is none, and one that does not eat what it got.
    // C: dog.c tamedog
    fn refuses_to_be_tamed(
        &mut self,
        mon: ActorId,
        obj: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // pacify angry shopkeeper but don't tame him/her/it/them
        if self.arena.actors[mon].mon.isshk {
            self.make_happy_shk(mon, false, events);
            return true;
        }
        let m = &self.arena.actors[mon];
        let Some(ptr) = self.mdat(mon) else {
            return true;
        };
        let demon_hero = self.youmonst_data().is_some_and(is_demon);
        let refuses = !m.mon.mcanmove
            || m.mon.isgd
            || m.mon.ispriest
            || m.mon.isminion
            || is_covetous(ptr)
            || is_human(ptr)
            || (is_demon(ptr) && !demon_hero);
        refuses
            || obj.is_some_and(|o| self.dogfood(mon, o) >= DogFood::Manfood)
            || self.is_quest_leader(self.arena.actors[mon].mon.m_id) // after dogfood's draws
    }

    /// It is a pet now: its extension, the food it was thrown, its weapon.
    // C: dog.c tamedog
    fn becomes_pet(
        &mut self,
        mon: ActorId,
        obj: Option<ItemId>,
        givemsg: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.arena.actors[mon].mon.edog.is_none() {
            self.newedog(mon);
            self.initedog(mon, true);
        } else {
            self.initedog(mon, false);
        }
        if let Some(food) = obj {
            // thrown food, eaten once the extension is set up
            let at = self.arena.actors[mon].coord;
            self.place_object_with(food, at, events);
            // it might grow into a larger, genocided monster
            if self.dog_eat(mon, food, at, true, false, events) == 2 {
                return true; // oops, it died
            }
        }
        if givemsg && self.canspotmon(&self.arena.actors[mon]) {
            let view = self.monster_view(mon);
            let line = Messages::mon_seems_friendly(&view, self.hallucination(), self.locale);
            say(events, &line);
        }
        if self.arena.actors[mon].mon.wormno != 0 {
            self.redraw_worm(mon); // C: dog.c tamedog
        }
        if self
            .mdat(mon)
            .is_some_and(|d| attacktype(d, AttackType::Weapon))
        {
            self.arena.actors[mon].mon.weapon_check = NEED_HTH_WEAPON;
            self.mon_wield_item(mon, events);
        }
        true
    }

    /// C `wary_dog(mtmp, was_dead)`: a pet that died or was saved from death
    /// comes back wild if its master killed it or abused it more than twice,
    /// peaceful on `rn2(abuse + 1)`; any other keeps `rn2(mtame + 1)` of its
    /// tameness.
    // C: dog.c wary_dog
    pub fn wary_dog(&mut self, mon: ActorId, was_dead: bool, events: &mut Vec<GameEvent>) {
        let quietly = was_dead;
        self.finish_meating(mon);
        if self.arena.actors[mon].tameness == 0 {
            return;
        }
        let m = &mut self.arena.actors[mon];
        let has_edog = !m.mon.isminion && m.mon.edog.is_some();
        // a pet that starved when it died: undo that now
        if let Some(edog) = m.mon.edog.as_mut().filter(|_| has_edog) {
            let penalty = edog.mhpmax_penalty.max(0) as u32;
            edog.mhpmax_penalty = 0;
            (m.max_hp, m.hp) = (m.max_hp + penalty, m.hp + penalty); // heal it
        }
        let edog = m.mon.edog.clone().filter(|_| has_edog);
        if let Some(e) = edog.as_ref().filter(|e| e.killed_by_u || e.abuse > 2) {
            self.set_mtame(mon, 0);
            self.arena.actors[mon].is_peaceful =
                (0..10).contains(&e.abuse) && self.rn2(e.abuse as u32 + 1) == 0;
            if !quietly && self.cansee(self.arena.actors[mon].coord) {
                self.wont_look_at_you(mon, events);
            }
        } else {
            // chance it goes wild anyway - Pet Sematary
            let tame = self.rn2(self.arena.actors[mon].tameness + 1);
            self.set_mtame(mon, tame);
            if tame == 0 {
                self.arena.actors[mon].is_peaceful = self.rn2(2) != 0;
            }
        }
        if self.arena.actors[mon].tameness == 0 {
            if !quietly && self.canspotmon(&self.arena.actors[mon]) {
                let peaceful = self.arena.actors[mon].is_peaceful;
                let view = self.monster_view(mon);
                say(
                    events,
                    &Messages::mon_no_longer_tame(&view, peaceful, self.locale),
                );
            }
            // a life-saved monster might be leashed
            if self.arena.actors[mon].mon.mleashed {
                self.m_unleash(mon, true, events);
            }
            if self.is_usteed(mon) {
                self.dismount_steed(Dismount::Thrown, events);
            }
        } else if has_edog {
            self.clean_pet_slate(mon, was_dead);
        }
    }

    /// "refuses to look you in the eye" or "avoids your gaze".
    // C: dog.c wary_dog
    fn wont_look_at_you(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if !self.youmonst_data().is_none_or(haseyes) {
            return;
        }
        let view = self.monster_view(mon);
        let line = if self.mdat(mon).is_some_and(haseyes) {
            let peaceful = self.arena.actors[mon].is_peaceful;
            Messages::mon_wont_look_at_you(&view, peaceful, self.locale)
        } else {
            Messages::mon_avoids_your_gaze(&view, self.locale)
        };
        say(events, &line);
    }

    /// It is still a pet: a clean slate; one that was dead starts its
    /// training anew.
    // C: dog.c wary_dog
    fn clean_pet_slate(&mut self, mon: ActorId, was_dead: bool) {
        let moves = self.scheduler.turn as i64;
        let Some(edog) = self.arena.actors[mon].mon.edog.as_mut() else {
            return;
        };
        edog.revivals += 1;
        (edog.killed_by_u, edog.abuse) = (false, 0);
        edog.ogoal = MCoord { x: -1, y: -1 };
        if was_dead || edog.hungrytime < moves + 500 {
            edog.hungrytime = moves + 500;
        }
        if was_dead {
            (edog.droptime, edog.dropdist, edog.whistletime) = (0, 10000, 0);
            edog.apport = 5;
        } // else lifesaved, so retain current values
    }

    /// C `abuse_dog(mtmp)`: a pet is mistreated: one less tame, half with
    /// aggravation or conflict. It yelps on `rn2(mtame)`, else growls; one
    /// that is leaving the level is silent.
    // C: dog.c abuse_dog
    pub fn abuse_dog(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let tame = self.arena.actors[mon].tameness;
        if tame == 0 {
            return;
        }
        let tame = if self.aggravate_monster() || self.conflict() {
            tame / 2
        } else {
            tame - 1
        };
        self.set_mtame(mon, tame);
        let m = &mut self.arena.actors[mon];
        if tame > 0 && !m.mon.isminion {
            if let Some(edog) = m.mon.edog.as_mut() {
                edog.abuse += 1;
            }
        }
        if tame == 0 && m.mon.mleashed {
            self.m_unleash(mon, true, events);
        }
        // no sound from a pet in the middle of leaving the level
        if self.arena.actors[mon].coord.x != 0 {
            if tame > 0 && self.rn2(tame) != 0 {
                self.yelp(mon, events);
            } else {
                self.growl(mon, events); // give them a moment's worry
            }
            if tame == 0 && self.arena.actors[mon].mon.wormno != 0 {
                self.redraw_worm(mon); // C: dog.c abuse_dog
            }
        }
    }
}
