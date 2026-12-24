//! What a missile does to the hero and where it lands (C mthrowu.c `thitu`,
//! `drop_throw`, `ucatchgem`, `u_catch_thrown_obj`, `m_useupall`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::inventory::{encumbrance_tier, EncumbranceTier};
use nethacked_data::{mondata, ItemKindId as K, Material, RoleId};
use nethacked_i18n::{objnam, Messages};
use nethacked_types::{Buc, Coord, ItemClass};

use crate::end::Killer;
use crate::events::GameEvent;
use crate::monmove::lined::M_SEEN_ACID;
use crate::potion::POTHIT_OTHER_THROW;
use crate::world::{say, SimulationWorld};
use crate::Attr;

/// C `stone_missile(o)` (obj.h:274): a gem or a rock that is not a ring.
pub(crate) fn stone_missile(material: Material, class: ItemClass) -> bool {
    matches!(material, Material::Gemstone | Material::Mineral) && class != ItemClass::Ring
}

impl SimulationWorld {
    /// C `mshot_xname`'s ordinal: `Some(i)` within a volley of `id`'s type.
    pub(crate) fn mshot_ordinal(&self, id: ItemId) -> Option<u32> {
        let shot = &self.attack.m_shot;
        let o = self.otyp(id).map(|k| k.0 as i16);
        (shot.n > 1 && o == Some(shot.o)).then_some(shot.i.max(0) as u32)
    }

    /// C `thitu(tlev, dam, objp, name)`: something that is not a monster's
    /// blow hits or misses the hero; `name` names it, else `obj` does.
    /// Returns whether it hit. `obj` is left `None` when it is used up.
    // C: mthrowu.c thitu
    pub fn thitu(
        &mut self,
        tlev: i32,
        dam: i32,
        obj: &mut Option<ItemId>,
        name: Option<&str>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let (onm, knm) = self.thitu_names(*obj, name);
        let is_acid = self.otyp(*obj) == Some(K::ACID_VENOM);
        let uac = self.arena.actors.get(self.player_id).map_or(10, |p| p.ac);
        let dieroll = self.rnd(20) as i32;
        let blind = self.blind(); // || !flags.verbose: verbose is on
        if uac + tlev <= dieroll {
            self.attack.mesg_given += 1;
            let line = match blind {
                true => Messages::thitu_it_misses(self.locale).to_string(),
                false => Messages::thitu_miss(&onm, uac + tlev > dieroll - 2, self.locale),
            };
            say(events, &line);
            return false;
        }
        let line = match blind {
            true => Messages::thitu_hit_unseen(dam, self.locale),
            false => Messages::thitu_hit(&onm, dam, self.locale),
        };
        say(events, &line);
        self.thitu_hits(dam, *obj, name.is_some(), knm, is_acid, events);
        // potionhit() uses up the potion
        *obj = obj.filter(|id| self.arena.items.contains_key(*id));
        true
    }

    /// `thitu`'s names: what the hero is hit by, and the killer.
    fn thitu_names(&mut self, obj: Option<ItemId>, name: Option<&str>) -> (String, Killer) {
        let locale = self.locale;
        let Some(name) = name else {
            let id = obj.expect("thitu: name & obj both null?");
            let shot = self.mshot_ordinal(id);
            let view = self.observed_view(id);
            let name = match view.quan > 1 {
                true => self.priced(view.clone(), |v| objnam::doname(v, locale)),
                false => objnam::mshot_xname(&view, shot, locale),
            };
            let knm = Killer::by(self.killer_xname_observe(id));
            let onm =
                Messages::thitu_onm(&name, objnam::obj_is_pname(&view), view.quan > 1, locale);
            return (onm, knm);
        };
        let lower = name.to_ascii_lowercase();
        // typed: C's own test of the text, mthrowu.c:97-98 strncmpi(name, "the ", 4)
        let article = ["the ", "an ", "a "].iter().any(|a| lower.starts_with(a));
        let knm = if article {
            Killer::by(name)
        } else {
            Killer::an(name)
        };
        let view = obj.map(|id| self.observed_view(id));
        let pname = view.as_ref().is_some_and(objnam::obj_is_pname);
        let plural = view.as_ref().is_some_and(|v| v.quan > 1);
        (Messages::thitu_onm(name, pname, plural, locale), knm)
    }

    /// `thitu`'s hit, after its line.
    fn thitu_hits(
        &mut self,
        dam: i32,
        obj: Option<ItemId>,
        named: bool,
        knm: Killer,
        is_acid: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let wobj = obj.and_then(|id| self.weapon_obj(id));
        let is_potion = wobj.as_ref().is_some_and(|o| o.class == ItemClass::Potion);
        let potion = obj.filter(|_| is_potion);
        let stone = wobj
            .as_ref()
            .is_some_and(|o| stone_missile(o.material, o.class));
        let passes = self.youmonst_data().is_some_and(mondata::passes_rocks);
        if is_acid && self.acid_resistance() {
            say(events, Messages::thitu_no_hurt(self.locale));
            self.monstseesu(M_SEEN_ACID);
        } else if stone && passes {
            say(events, Messages::thitu_passes(named, self.locale));
        } else if let Some(potion) = potion {
            // an explosion which scatters objects might hit hero with one
            self.potionhit(self.player_id, potion, POTHIT_OTHER_THROW, events);
        } else {
            let silver = wobj
                .as_ref()
                .is_some_and(|o| o.material == Material::Silver);
            if silver && self.hate_silver() {
                say(events, Messages::thitu_silver(self.locale));
                self.exercise(Attr::Con, false, events);
            }
            if is_acid {
                say(events, Messages::thitu_burns(self.locale));
                self.monstunseesu(M_SEEN_ACID);
            }
            self.losehp(dam, knm, events);
            self.exercise(Attr::Str, false, events);
        }
    }

    /// C `Hate_silver` (youprop.h:401): a lycanthrope, or a form that hates
    /// silver.
    pub(crate) fn hate_silver(&self) -> bool {
        self.plight.ulycn.is_some()
            || self
                .youmonst_data()
                .is_some_and(crate::monmove::resist::hates_silver)
    }

    /// C `drop_throw(obj, ohit, x, y)`: the missile breaks, or lands at
    /// `at`. Returns whether it is gone.
    // C: mthrowu.c drop_throw
    pub(crate) fn drop_throw(
        &mut self,
        obj: ItemId,
        ohit: bool,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let otyp = self.otyp(obj);
        let venom = self.arena.items[obj].class == ItemClass::Venom;
        let broken = if otyp == Some(K::CREAM_PIE) || venom || (ohit && otyp == Some(K::EGG)) {
            true
        } else {
            let wobj = self.weapon_obj(obj);
            ohit && wobj.is_some_and(|w| self.should_mulch_missile(&w))
        };
        if broken {
            self.delobj(obj, events);
        } else {
            if self.down_gate(at) != -1 && self.ship_object(obj, at, false, events) {
                self.attack.thrownobj = None;
                return true;
            }
            let mut mtmp = self.m_at(at);
            if self.flooreffects(obj, at, "fall", events) {
                self.attack.thrownobj = None;
                return true;
            }
            self.place_object_with(obj, at, events);
            if mtmp.is_none() && at == self.hero_coord() {
                mtmp = Some(self.player_id);
            }
            if let Some(m) = mtmp.filter(|_| ohit) {
                self.passive_obj(m, Some(obj), None, events);
            }
            self.stackobj(obj, events);
        }
        self.attack.thrownobj = None;
        broken
    }

    /// C `ucatchgem(gem, mon)`: a hero who is a unicorn catches a gem, or
    /// catches glass and drops it. Returns whether she did.
    // C: mthrowu.c ucatchgem
    pub(crate) fn ucatchgem(
        &mut self,
        gem: ItemId,
        mon: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // won't catch rock or gray stone; catch (then drop) worthless glass
        let Some(otyp) = self.otyp(gem) else {
            return false;
        };
        let unicorn = self.youmonst_data().is_some_and(mondata::is_unicorn);
        // C's markers (objects.h): FIRST_GLASS_GEM, LAST_GLASS_GEM
        let index = otyp.obj_index();
        if index > K::WORTHLESS_VIOLET_GLASS.obj_index() || !unicorn {
            return false;
        }
        let gem_xname = self.xname_observe(gem);
        let view = self.monster_view(mon);
        if index >= K::WORTHLESS_WHITE_GLASS.obj_index() {
            say(events, &Messages::ucatch_glass(&gem_xname, self.locale));
            say(events, &Messages::ucatch_junk(&view, self.locale));
            self.makeknown(otyp);
            self.dropy(gem, events);
        } else {
            say(events, &Messages::ucatch_gift(&view, self.locale));
            let drop = Messages::ucatch_gem_drop(&gem_xname, self.locale);
            let hold = Messages::ucatch_gem_hold(self.locale);
            self.hold_another_object(gem, Some(drop), Some(hold), events);
        }
        true
    }

    /// C `u_catch_thrown_obj(otmp)`: a hero with a free hand may catch what
    /// is thrown at her. Returns whether she did.
    // C: mthrowu.c u_catch_thrown_obj
    pub(crate) fn u_catch_thrown_obj(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let deft = matches!(self.role_id, Some(RoleId::Monk | RoleId::Rogue));
        let catch_chance = 100 - self.acurr(Attr::Dex) - if deft { 20 } else { 0 };
        let t = &self.hero.afflictions.transient;
        let impaired =
            self.blind() || t.confused > 0 || t.stunned > 0 || self.fumbling() || self.unaware();
        let venom = self.arena.items[otmp].class == ItemClass::Venom;
        let nohands = self.youmonst_data().is_some_and(mondata::nohands);
        if impaired || venom || nohands || !self.freehand() {
            return false;
        }
        let wt = self.hero_carried_weight() + self.arena.items[otmp].weight;
        if encumbrance_tier(wt, self.hero_weight_capacity()) > EncumbranceTier::Burdened {
            return false;
        }
        if self.rn2(catch_chance.max(1) as u32) != 0 {
            return false;
        }
        let name = self.simpleonames(otmp);
        let buf = Messages::ucatch_thrown(&name, self.locale);
        let drop = Messages::ucatch_thrown_drop(&name, self.locale);
        self.hold_another_object(otmp, Some(drop), Some(&buf), events);
        true
    }

    /// C `freehand()`: a hand that holds no welded two-hander and no cursed
    /// shield beside a welded weapon.
    // C: engrave.c freehand
    pub(crate) fn freehand(&self) -> bool {
        let Some(uwep) = self.uwep() else {
            return true;
        };
        let bimanual = self.weapon_obj(uwep).is_some_and(|w| w.bimanual);
        let shield = self.worn_in(nethacked_core::ac::ArmorSlot::Shield);
        let cursed = |id: ItemId| self.arena.items[id].buc == Buc::Cursed;
        !self.welded(Some(uwep)) || (!bimanual && !shield.is_some_and(cursed))
    }

    /// C `m_useupall(mon, obj)`: the whole stack leaves `mon`'s pack and is
    /// gone.
    // C: mthrowu.c m_useupall
    pub(crate) fn m_useupall(&mut self, mon: ActorId, obj: ItemId, events: &mut Vec<GameEvent>) {
        self.extract_from_minvent(mon, obj, true, false, events);
        self.obfree(obj);
    }
}
