//! A missile that someone other than the hero threw hits or misses a
//! monster (C mthrowu.c `ohitmon`), and whether it blinds (C mondata.c
//! `can_blnd` for a thrown or spat object).

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{mondata, ItemKindId as K, Material, Prop, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::ItemClass;

use super::hero::stone_missile;
use crate::events::GameEvent;
use crate::mdeath::XKILL_NOMSG;
use crate::potion::POTHIT_OTHER_THROW;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `ohitmon(mtmp, otmp, range, verbose)`: `otmp` reaches `mtmp` at
    /// `gb.bhitpos`. Returns whether it stopped there (it hit, or its range
    /// is used up); `range` -1 keeps it going after a hit.
    // C: mthrowu.c ohitmon
    pub(crate) fn ohitmon(
        &mut self,
        mtmp: ActorId,
        otmp: ItemId,
        range: i32,
        verbose: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let at = self.attack.bhitpos.unwrap_or(self.arena.actors[mtmp].coord);
        let m = &self.arena.actors[mtmp];
        self.attack.notonhead = at != m.coord;
        let ismimic = !matches!(m.mon.m_ap_type, MApType::Nothing | MApType::Monster);
        let vis = self.cansee(at);
        if vis {
            self.observe_object(otmp);
        }
        let tmp = self.ohitmon_tohit(mtmp, otmp);
        if tmp < self.rnd(20) as i32 {
            if !ismimic {
                if vis {
                    let target = self.miss_target(mtmp); // miss()
                    let shot = self.mshot_ordinal(otmp);
                    let line = self
                        .distant_name(otmp, |v, l| Messages::missile_misses(v, shot, &target, l));
                    say(events, &line);
                } else if verbose && self.attack.mtarget.is_none() {
                    say(events, Messages::ohitmon_it_is_missed(self.locale));
                }
            }
            if range == 0 {
                // Last position; object drops
                let c = self.arena.actors[mtmp].coord;
                self.drop_throw(otmp, false, c, events);
                return true;
            }
            false
        } else if self.arena.items[otmp].class == ItemClass::Potion {
            if ismimic {
                self.seemimic(mtmp, events);
            }
            self.arena.actors[mtmp].mon.msleeping = false;
            // probably thrown by a monster
            self.potionhit(mtmp, otmp, POTHIT_OTHER_THROW, events);
            true
        } else {
            self.ohitmon_hits(mtmp, otmp, range, (vis, verbose, ismimic), events)
        }
    }

    /// `ohitmon`'s to-hit: the target's AC, the missile, and the archer's
    /// level against the monster it aimed at.
    fn ohitmon_tohit(&mut self, mtmp: ActorId, otmp: ItemId) -> i32 {
        let Some(wobj) = self.weapon_obj(otmp) else {
            return 5 + self.find_mac(mtmp);
        };
        let target = self.weapon_target(mtmp);
        let mut tmp = 5 + self.find_mac(mtmp) + self.omon_adj(mtmp, &wobj, &target, false);
        if let Some(archer) = self
            .attack
            .marcher
            .filter(|_| self.attack.mtarget == Some(mtmp))
        {
            let lev = self.arena.actors[archer].level as i32;
            if lev > 5 {
                tmp += lev - 5;
            }
            if let Some(launcher) = self.wielded_by(archer) {
                tmp += self.spec_abon(launcher, mtmp);
            }
        }
        tmp
    }

    /// `ohitmon`'s hit of anything but a potion.
    fn ohitmon_hits(
        &mut self,
        mtmp: ActorId,
        otmp: ItemId,
        range: i32,
        (vis, verbose, ismimic): (bool, bool, bool),
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let wobj = self.weapon_obj(otmp);
        let material = wobj.as_ref().map_or(Material::NoMaterial, |w| w.material);
        let class = self.arena.items[otmp].class;
        let passes = self.mdat(mtmp).is_some_and(mondata::passes_rocks);
        let harmless = stone_missile(material, class) && passes;
        let target = self.weapon_target(mtmp);
        let mut damage = wobj.as_ref().map_or(0, |w| self.dmgval(w, &target));
        let otyp = self.otyp(otmp);
        if otyp == Some(K::ACID_VENOM) && self.resists_elem(mtmp, Prop::AcidRes) {
            damage = 0;
        }
        if ismimic {
            self.seemimic(mtmp, events);
        }
        self.arena.actors[mtmp].mon.msleeping = false;
        let unseen = verbose && self.attack.mtarget.is_none();
        self.ohitmon_hit_line(mtmp, otmp, damage, harmless, (vis, unseen), events);
        damage = self.ohitmon_poison(mtmp, otmp, damage, vis, events);
        self.ohitmon_silver_acid(mtmp, otmp, material, (vis, unseen), events);
        if otyp == Some(K::EGG) && self.egg_petrifies(otmp) {
            if !self.munstone(mtmp, false, events) {
                self.minstapetrify(mtmp, false, events);
            }
            if self.resists_elem(mtmp, Prop::StoneRes) {
                damage = 0;
            }
        }
        if !harmless && !self.arena.actors[mtmp].is_dead {
            self.ohitmon_damage(mtmp, otmp, damage, range, vis || unseen, events);
        }
        self.ohitmon_blinds(mtmp, otmp, vis, events);
        if !self.arena.actors[mtmp].is_dead && !self.attack.mon_moving {
            self.setmangry(mtmp, true, events);
        }
        let at = self.attack.bhitpos.unwrap_or(self.arena.actors[mtmp].coord);
        let objgone = self.drop_throw(otmp, true, at, events);
        if !objgone && range == -1 {
            // special case: free it for motion again
            self.arena
                .set_location(otmp, nethacked_arena::ItemLocation::Limbo);
            return false;
        }
        true
    }

    /// `ohitmon`'s "The dart hits the newt." or "Splat!  The newt is hit
    /// with an egg!"
    fn ohitmon_hit_line(
        &mut self,
        mtmp: ActorId,
        otmp: ItemId,
        damage: i32,
        harmless: bool,
        (vis, unseen): (bool, bool),
        events: &mut Vec<GameEvent>,
    ) {
        // not modelled: Soundeffect(se_splat_egg) (sound)
        let egg = self.otyp(otmp) == Some(K::EGG);
        let view = self.monster_view(mtmp);
        let line = if vis && egg {
            let what = match self.arena.items[otmp].obj.known {
                true => self
                    .corpse_def(&self.arena.items[otmp])
                    .map(|d| d.name.clone()),
                false => None,
            };
            let what = what.map_or("an".to_string(), |n| nethacked_i18n::grammar::an(&n));
            Messages::ohitmon_splat(&view, &what, self.locale)
        } else if vis {
            let g = harmless.then(|| self.mon_gender(mtmp));
            let how = Messages::ohitmon_how(g, damage, self.locale);
            let target = self.hit_target(mtmp); // hit()
            let shot = self.mshot_ordinal(otmp);
            self.distant_name(otmp, |v, l| {
                Messages::missile_hits(v, shot, &target, &how, l)
            })
        } else if unseen {
            Messages::ohitmon_is_hit(egg, &view, damage, self.locale)
        } else {
            return;
        };
        say(events, &line);
    }

    /// `ohitmon`'s poisoned missile: more damage, or deadly.
    fn ohitmon_poison(
        &mut self,
        mtmp: ActorId,
        otmp: ItemId,
        damage: i32,
        vis: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let item = &self.arena.items[otmp];
        let skill = self.weapon_obj(otmp).and_then(|w| w.skill);
        if !(item.poisoned && self.is_poisonable(item, skill)) {
            return damage;
        }
        if self.resists_elem(mtmp, Prop::PoisonRes) {
            if vis {
                let view = self.monster_view(mtmp);
                say(
                    events,
                    &Messages::ohitmon_poison_resisted(&view, self.locale),
                );
            }
            return damage;
        }
        if self.rn2(30) != 0 {
            return damage + self.rnd(6) as i32;
        }
        if vis {
            say(events, Messages::ohitmon_poison_deadly(self.locale));
        }
        self.arena.actors[mtmp].hp as i32
    }

    /// `ohitmon`'s silver that sears and acid that burns.
    fn ohitmon_silver_acid(
        &mut self,
        mtmp: ActorId,
        otmp: ItemId,
        material: Material,
        (vis, unseen): (bool, bool),
        events: &mut Vec<GameEvent>,
    ) {
        let view = self.monster_view(mtmp);
        if material == Material::Silver && self.mon_hates_silver(mtmp) {
            let mdat = self.mdat(mtmp);
            let flesh = mdat.is_some_and(|d| !mondata::noncorporeal(d) && !mondata::amorphous(d));
            if vis {
                say(
                    events,
                    &Messages::ohitmon_silver_sears(&view, flesh, self.locale),
                );
            } else if unseen {
                say(events, Messages::ohitmon_seared(flesh, self.locale));
            }
        }
        let c = self.arena.actors[mtmp].coord;
        if self.otyp(otmp) == Some(K::ACID_VENOM) && self.cansee(c) {
            if self.resists_elem(mtmp, Prop::AcidRes) {
                if vis || unseen {
                    say(events, &Messages::ohitmon_unaffected(&view, self.locale));
                }
            } else if vis {
                // not modelled: hliquid's hallucinatory liquid (M7)
                say(events, &Messages::ohitmon_acid_burns(&view, self.locale));
            } else if unseen {
                say(events, Messages::ohitmon_it_is_burned(self.locale));
            }
        }
    }

    /// `ohitmon`'s damage, and the death it may bring.
    fn ohitmon_damage(
        &mut self,
        mtmp: ActorId,
        otmp: ItemId,
        damage: i32,
        range: i32,
        tell: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let m = &mut self.arena.actors[mtmp];
        m.hp = (m.hp as i32 - damage).max(0) as u32;
        if m.hp > 0 {
            return;
        }
        if tell {
            let m = &self.arena.actors[mtmp];
            let nonliving = self.mdat(mtmp).is_some_and(mondata::nonliving);
            let destroyed = nonliving || self.is_vampshifter(mtmp) || !self.canspotmon(m);
            let view = self.monster_view(mtmp);
            say(
                events,
                &Messages::ohitmon_dies(&view, destroyed, self.locale),
            );
        }
        // C otrapped: the hero set off the rolling boulder trap herself
        let boulder_rolled =
            self.otyp(otmp) == Some(K::BOULDER) && range < 0 && !self.arena.items[otmp].trapped;
        if !self.attack.mon_moving && !boulder_rolled {
            self.xkilled(mtmp, XKILL_NOMSG, events);
        } else {
            self.mondied(mtmp, events);
        }
    }

    /// `ohitmon`'s pie or venom in the eyes: "The newt is blinded by the
    /// venom."
    fn ohitmon_blinds(
        &mut self,
        mtmp: ActorId,
        otmp: ItemId,
        vis: bool,
        events: &mut Vec<GameEvent>,
    ) {
        // blinding venom and cream pie do 0 damage, but verify that the
        // target is still alive anyway
        if self.arena.actors[mtmp].is_dead || !self.can_blnd_obj(mtmp, otmp) {
            return;
        }
        if vis && self.arena.actors[mtmp].mon.mcansee {
            let what = if self.arena.items[otmp].class == ItemClass::Venom {
                "venom".to_string()
            } else if self.otyp(otmp) == Some(K::CREAM_PIE) {
                "pie".to_string()
            } else {
                self.xname_observe(otmp) // catchall; not used
            };
            let view = self.monster_view(mtmp);
            say(
                events,
                &Messages::ohitmon_blinded(&view, &what, self.locale),
            );
        }
        let m = &mut self.arena.actors[mtmp].mon;
        m.mcansee = false;
        let tmp = (i32::from(m.mblinded) + self.rnd(25) as i32 + 20).min(127);
        self.arena.actors[mtmp].mon.mblinded = tmp as u8;
    }

    /// C `can_blnd(NULL, mdef, AT_WEAP or AT_SPIT, obj)`: a thrown cream pie
    /// or spat blinding venom blinds `mdef` (the hero or a monster).
    // C: mondata.c can_blnd
    pub(crate) fn can_blnd_obj(&self, mdef: ActorId, obj: ItemId) -> bool {
        let is_you = mdef == self.player_id;
        let data = if is_you {
            self.youmonst_data()
        } else {
            self.mdat(mdef)
        };
        // no eyes protect against all attacks for now
        if !data.is_some_and(mondata::haseyes) {
            return false;
        }
        let m = &self.arena.actors[mdef].mon;
        if !is_you && !m.mcansee && m.mblinded == 0 {
            return false; // mon_perma_blind
        }
        match self.otyp(obj) {
            Some(K::CREAM_PIE) => !(is_you && self.blindfolded()),
            Some(K::BLINDING_VENOM) => {
                // all ublindf, including LENSES, protect, cream-pies too
                if is_you && (self.worn.ublindf.is_some() || self.plight.ucreamed > 0) {
                    return false;
                }
                let helmet = match is_you {
                    true => self.worn_in(ArmorSlot::Helmet),
                    false => self.which_armor(mdef, WornMask::W_ARMH),
                };
                !helmet.is_some_and(|h| self.objdescr_is(h, "visored helmet"))
            }
            Some(K::POT_BLINDNESS) => true, // no defense
            _ => false,                     // other objects cannot cause blindness yet
        }
    }
}
