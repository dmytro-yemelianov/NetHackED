//! The anti-magic field and the polymorph trap (C trap.c
//! `trapeffect_anti_magic`, `trapeffect_poly_trap`), card T1.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::monsters::AttackType;
use nethacked_data::{mondata, ItemClass, ItemKindId as K, WornMask};
use nethacked_i18n::{Lethargy, Messages};
use nethacked_types::{Coord, DamageType};

use crate::afflict::NOTELL;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::mdeath::{KilledHow, NC_SHOW_MSG};
use crate::mgear::species::attacktype;
use crate::mon_types::MTrap;
use crate::mtrap::mintrapflags::VIASITTING;
use crate::polyself::POLY_NOFLAGS;
use crate::ray::c_oclass;
use crate::world::{say, SimulationWorld};

/// The artifacts that give magic resistance as they are carried: `CARY(
/// AD_MAGM)` of C artilist.h:221, 257 and 293.
const CARRIED_MAGM: [&str; 3] = [
    "ART_ORB_OF_DETECTION",
    "ART_MAGIC_MIRROR_OF_MERLIN",
    "ART_YENDORIAN_EXPRESS_CARD",
];

impl SimulationWorld {
    /// `defends_when_carried(AD_MAGM, otmp)` of C.
    // C: part of `defends_when_carried` (artifact.c)
    fn carried_defends_magm(&self, obj: ItemId) -> bool {
        let art = self.get_artifact(obj);
        art.is_some_and(|a| CARRIED_MAGM.contains(&self.ruleset.artifacts[a].id.as_str()))
    }

    /// C `trapeffect_anti_magic(mtmp, trap, trflags)`.
    // C: trap.c trapeffect_anti_magic
    pub(super) fn trapeffect_anti_magic(
        &mut self,
        mon: ActorId,
        trap: Coord,
        events: &mut Vec<GameEvent>,
    ) -> MTrap {
        let hero = mon == self.player_id;
        // iron shoes protect against antimagic traps only if positively
        // enchanted; the trap drains the enchantment rather than the wearer
        let shoes = self
            .which_armor(mon, WornMask::W_ARMF)
            .filter(|s| self.wearing_iron_shoes(mon) && self.arena.items[*s].enchantment > 0);
        if let Some(shoes) = shoes {
            // no message if a monster does this, it isn't visible enough
            if hero {
                self.seetrap(trap);
                let name = self.yname_observe(shoes);
                say(events, &Messages::lethargic_aura(&name, self.locale));
                self.costly_alteration(shoes, crate::shk::COST_DECHNT, events);
            }
            self.arena.items[shoes].enchantment -= 1;
            return MTrap::NotCaught;
        }
        if !hero {
            return self.anti_magic_mon(mon, trap, events);
        }
        self.seetrap(trap);
        if self.antimagic() {
            self.anti_magic_implodes(events);
        }
        // if the drain amount is more than hero's maximum energy then up to
        // half of the amount comes directly out of maximum, the rest comes
        // out of current energy
        let mut drain = self.d(2, 6);
        let halfd = self.rnd(drain / 2);
        let exclaim_it = self.player_max_pw > drain;
        if exclaim_it {
            self.player_max_pw -= halfd;
            drain -= halfd;
        }
        self.drain_en(drain, exclaim_it, events);
        MTrap::NotCaught
    }

    /// The field hurts a hero who resists magic.
    // C: trap.c trapeffect_anti_magic
    fn anti_magic_implodes(&mut self, events: &mut Vec<GameEvent>) {
        let mut dmg = self.rnd(4) as i32;
        let hp = self.arena.actors[self.player_id].hp as i32; // u.mh or u.uhp
                                                              // Half_XXX_damage has opposite its usual effect (approx) but isn't
                                                              // cumulative if hero has more than one
        if self.half_physical_damage() || self.half_spell_damage() {
            dmg += self.rnd(4) as i32;
        }
        // give Magicbane wielder dose of own medicine
        if self.u_wield_art("ART_MAGICBANE") {
            dmg += self.rnd(4) as i32;
        }
        // having an artifact--other than own quest one--which confers magic
        // resistance simply by being carried also increases the effect
        let mut pack = self.invent().into_iter();
        if pack.any(|o| self.carried_defends_magm(o) && !self.is_quest_artifact(o)) {
            dmg += self.rnd(4) as i32;
        }
        if self.passes_walls() {
            dmg = (dmg + 3) / 4;
        }
        let how = if dmg >= hp {
            Lethargy::Torpid
        } else if dmg >= hp / 4 {
            Lethargy::Lethargic
        } else {
            Lethargy::Sluggish
        };
        say(events, Messages::feel_implosion(how, self.locale));
        // opposite of magical explosion
        self.losehp(dmg, Killer::an("anti-magic implosion"), events);
    }

    /// `trapeffect_anti_magic` of a monster: similar to hero's case, more or
    /// less.
    // C: trap.c trapeffect_anti_magic
    fn anti_magic_mon(&mut self, mon: ActorId, trap: Coord, events: &mut Vec<GameEvent>) -> MTrap {
        let in_sight = self.trap_in_sight(mon);
        if !self.resists_magm(mon) {
            // lose spell energy
            let casts = self.mdat(mon).is_some_and(|d| {
                attacktype(d, AttackType::Magic) || attacktype(d, AttackType::Breath)
            });
            if !self.arena.actors[mon].is_cancelled && casts {
                let more = self.d(2, 6) as u8;
                let m = &mut self.arena.actors[mon];
                m.mspec_used = m.mspec_used.saturating_add(more);
                if in_sight {
                    self.seetrap(trap);
                    let who = self.monster_view(mon);
                    say(events, &Messages::mon_seems_lethargic(&who, self.locale));
                }
            }
            return self.mtrap_result(mon, false);
        }
        // take some damage
        let mut dmg = self.rnd(4);
        if self.is_art(self.arena.actors[mon].mon.mw, "ART_MAGICBANE") {
            dmg += self.rnd(4);
        }
        let mut pack = self.minvent(mon).into_iter();
        if pack.any(|o| self.carried_defends_magm(o)) {
            dmg += self.rnd(4);
        }
        if self.mdat(mon).is_some_and(mondata::passes_walls) {
            dmg = dmg.div_ceil(4);
        }
        if in_sight {
            self.seetrap(trap);
        }
        let m = &mut self.arena.actors[mon];
        m.hp = m.hp.saturating_sub(dmg);
        if m.hp == 0 {
            let line = in_sight.then_some("compression from an anti-magic field");
            let how = KilledHow::Attack(DamageType::MagicMissile);
            self.monkilled(mon, line, how, events);
        }
        self.mtrap_result(mon, self.deadmonster(mon))
    }

    /// C `trapeffect_poly_trap(mtmp, trap, trflags)`.
    // C: trap.c trapeffect_poly_trap
    pub(super) fn trapeffect_poly_trap(
        &mut self,
        mon: ActorId,
        trap: Coord,
        trflags: u32,
        events: &mut Vec<GameEvent>,
    ) -> MTrap {
        if mon != self.player_id {
            return self.poly_trap_mon(mon, trap, events);
        }
        self.seetrap(trap);
        self.onto_poly_trap(trflags & VIASITTING != 0, events);
        if self.wearing_iron_shoes(mon) {
            self.deltrap(trap, events);
            if let Some(uarmf) = self.worn.uarmf {
                let boots = self.yname2_observe(uarmf);
                say(events, &Messages::boots_warp(&boots, self.locale));
                let id = self.other_iron_shoes(uarmf);
                self.poly_obj(uarmf, Some(id), events);
                if let Some(uarmf) = self.worn.uarmf {
                    let line = self.prinv(None, uarmf, None, 0);
                    say(events, &line);
                }
            }
        } else if self.antimagic() || self.unchanging() {
            // not modelled: shieldeff(u.ux, u.uy) (M8)
            say(events, Messages::feel_polymorph_trap(false, self.locale));
            // Trap did nothing; don't remove it --KAA
        } else {
            self.steedintrap(trap, None, events);
            self.deltrap(trap, events); // delete trap before polymorph
            say(events, Messages::feel_polymorph_trap(true, self.locale));
            self.polyself(POLY_NOFLAGS, events);
        }
        MTrap::NotCaught
    }

    /// What a polymorph trap makes of `shoes` of iron.
    // C: trap.c trapeffect_poly_trap
    fn other_iron_shoes(&self, shoes: ItemId) -> K {
        match self.otyp(shoes) {
            Some(K::IRON_SHOES) => K::KICKING_BOOTS,
            _ => K::IRON_SHOES,
        }
    }

    /// How the hero comes onto the polymorph trap.
    // C: trap.c trapeffect_poly_trap
    fn onto_poly_trap(&mut self, viasitting: bool, events: &mut Vec<GameEvent>) {
        // suppress article in various steed messages when using its name
        // (which won't occur when hallucinating)
        let steed = self.hero.mount.as_ref().map(|m| m.steed_id);
        let named = steed.is_some_and(|s| self.arena.actors[s].mon.mgivenname.is_some())
            && !self.hallucination();
        let view = steed.map(|s| self.monster_view(s));
        let verb = self.u_locomotion("step");
        let steed = view.as_ref().map(|v| (v, named));
        let line = Messages::onto_polymorph_trap(viasitting, steed, &verb, self.locale);
        say(events, &line);
    }

    /// `trapeffect_poly_trap` of a monster.
    // C: trap.c trapeffect_poly_trap
    fn poly_trap_mon(&mut self, mon: ActorId, trap: Coord, events: &mut Vec<GameEvent>) -> MTrap {
        let in_sight = self.trap_in_sight(mon);
        let shoes = self
            .which_armor(mon, WornMask::W_ARMF)
            .filter(|_| self.wearing_iron_shoes(mon));
        if let Some(shoes) = shoes {
            // remove and readd the shoes to forcibly unwear them
            self.extract_from_minvent(mon, shoes, true, true, events);
            if self.mpickobj(mon, shoes, events) {
                return MTrap::NotCaught; // impossible: destroyed
            }
            let id = self.other_iron_shoes(shoes);
            let shoes = self.poly_obj(shoes, Some(id), events);
            // now equip them again
            self.arena.actors[mon].mon.misc_worn_check |= WornMask::W_ARMF.bits();
            self.arena.items[shoes].obj.owornmask = WornMask::W_ARMF.bits();
            self.update_mon_extrinsics(mon, shoes, true, true, events);
        } else if self.resists_magm(mon) {
            self.shieldeff_mon(mon, events);
        } else {
            let changed = self.polymorph_trap_changes(mon, events);
            if changed && in_sight {
                self.seetrap(trap);
            }
        }
        MTrap::NotCaught
    }

    /// `!resist(mon, WAND_CLASS, 0, NOTELL)`, then `newcham` with its line;
    /// whether it did not resist.
    // C: trap.c trapeffect_poly_trap, steedintrap
    pub(super) fn polymorph_trap_changes(
        &mut self,
        mon: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.resist(mon, c_oclass(ItemClass::Wand), 0, NOTELL, events) {
            return false;
        }
        let mon_moving = self.attack.mon_moving;
        self.newcham(mon, None, NC_SHOW_MSG, mon_moving, events);
        true
    }
}
