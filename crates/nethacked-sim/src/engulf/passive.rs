//! What a monster's passive attack does to the hero who hits it, and to
//! what she hits it with (C uhitm.c `passive`, `passive_obj`).

use std::sync::Arc;

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{ItemClass, MonsterDef, MonsterSpeciesId as Pm, WornMask};
use nethacked_i18n::{EngulfLine, Messages};
use nethacked_types::{Attack, AttackType as At, DamageType};

use crate::attributes::Attr;
use crate::polyself::{AD_COLD, AD_ELEC, AD_FIRE};

use super::first_none_slot;
use crate::elements::{ErodeType, EF_GREASE, EF_VERBOSE};
use crate::end::EndHow;
use crate::events::GameEvent;
use crate::mhitm::damage::attk_protection;
use crate::mon_types::MAttk;
use crate::monmove::lined::{M_SEEN_ACID, M_SEEN_COLD, M_SEEN_ELEC, M_SEEN_FIRE, M_SEEN_MAGR};
use crate::world::{say, SimulationWorld};

/// The hero's blow that `passive` answers.
#[derive(Clone, Copy)]
struct Blow {
    weapon: Option<ItemId>,
    mhitb: bool,
    aatyp: At,
    wep_was_destroyed: bool,
}

/// C `aatyp == AT_WEAP || aatyp == AT_CLAW || aatyp == AT_MAGC || aatyp
/// == AT_TUCH`: a blow whose weapon or hand the passive attack reaches.
fn reaches_weapon(aatyp: At) -> bool {
    matches!(aatyp, At::Weapon | At::Claw | At::Magic | At::Touch)
}

impl SimulationWorld {
    /// C `passive(mon, weapon, mhitb, maliveb, aatyp, wep_was_destroyed)`:
    /// `mon`'s passive attack answers the hero's blow. `malive | mhit`, or
    /// `M_ATTK_DEF_DIED` when she turned to stone.
    // C: uhitm.c passive
    #[allow(clippy::too_many_arguments)]
    pub fn passive(
        &mut self,
        mon: ActorId,
        weapon: Option<ItemId>,
        mhitb: bool,
        malive: bool,
        aatyp: At,
        wep_was_destroyed: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let mhit = if mhitb { MAttk::HIT } else { MAttk::MISS };
        let answer = (if malive { MAttk::HIT } else { MAttk::MISS } | mhit).0 as i32;
        let rules = Arc::clone(&self.ruleset);
        // not modelled: the answer of one the blow knocked off the level: its
        // record is with the travellers by now (M8)
        let rec = self.arena.actors.get(mon);
        let Some(ptr) = rec.and_then(|m| rules.monster_for_actor(m)) else {
            return answer;
        };
        let Some(pattk) = first_none_slot(ptr, false) else {
            return answer;
        };
        let tmp = if pattk.n != 0 {
            self.d(u32::from(pattk.n), u32::from(pattk.d)) as i32
        } else if pattk.d != 0 {
            self.d(self.arena.actors[mon].level + 1, u32::from(pattk.d)) as i32
        } else {
            0
        };
        let blow = Blow {
            weapon,
            mhitb,
            aatyp,
            wep_was_destroyed,
        };
        // These affect you even if they just died.
        if self.passive_dead_or_alive(mon, &pattk, blow, tmp, events) {
            return MAttk::DEF_DIED.0 as i32;
        }
        // These only affect you if they still live.
        if malive && !self.arena.actors[mon].is_cancelled && self.rn2(3) != 0 {
            self.passive_alive(mon, ptr, &pattk, tmp, events);
        }
        answer
    }

    /// C `passive`'s first switch, what a passive attack does whether its
    /// owner lives or not. True when the hero turned to stone.
    // shieldeff only animates the display
    // C: part of uhitm.c passive
    fn passive_dead_or_alive(
        &mut self,
        mon: ActorId,
        pattk: &Attack,
        b: Blow,
        tmp: i32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let mcan = self.arena.actors[mon].is_cancelled;
        match pattk.ad {
            DamageType::Fire if b.mhitb && !mcan && b.weapon.is_some() => {
                self.passive_erodes(mon, pattk, b, ErodeType::Burn, true, events);
            }
            DamageType::Acid => {
                if b.mhitb && self.rn2(2) != 0 {
                    self.passive_acid(mon, tmp, events);
                }
                if b.mhitb && b.weapon.is_some() {
                    self.passive_erodes(mon, pattk, b, ErodeType::Corrode, true, events);
                }
                self.exercise(Attr::Str, false, events);
            }
            DamageType::Stone if b.mhitb => return self.passive_stones(mon, b, events),
            DamageType::Rust | DamageType::Corrode if b.mhitb && !mcan && b.weapon.is_some() => {
                let kind = match pattk.ad {
                    DamageType::Rust => ErodeType::Rust,
                    _ => ErodeType::Corrode,
                };
                self.passive_erodes(mon, pattk, b, kind, false, events);
            }
            DamageType::MagicMissile => self.passive_missiles(mon, tmp, events),
            DamageType::Disenchant if b.mhitb => self.passive_disenchants(mon, pattk, b, events),
            _ => {}
        }
        false
    }

    /// C `passive`'s `AD_MAGM`, the wrath of the gods for attacking the
    /// Oracle: magic missiles of `tmp` damage, which magic resistance stops.
    // C: part of uhitm.c passive
    fn passive_missiles(&mut self, mon: ActorId, tmp: i32, events: &mut Vec<GameEvent>) {
        // wrath of gods for attacking Oracle
        if self.antimagic() {
            self.monstseesu(M_SEEN_MAGR);
            say(
                events,
                Messages::engulf_line(EngulfLine::HailMisses, self.locale),
            );
        } else {
            say(
                events,
                Messages::engulf_line(EngulfLine::HitByMissiles, self.locale),
            );
            self.mdamageu(mon, tmp, events);
            self.monstunseesu(M_SEEN_MAGR);
        }
    }

    /// C `passive`'s `AD_ENCH` of a blow that hit: the weapon or the hand
    /// that hit is disenchanted.
    // C: part of uhitm.c passive
    fn passive_disenchants(
        &mut self,
        mon: ActorId,
        pattk: &Attack,
        b: Blow,
        events: &mut Vec<GameEvent>,
    ) {
        // disenchant weapon or the hand that hit
        // C's aatyp >= AT_STNG && aatyp < AT_WEAP
        let at_stng_to_weap = matches!(
            b.aatyp,
            At::Sting
                | At::Hug
                | At::Spit
                | At::Engulf
                | At::Breath
                | At::Explode
                | At::Boom
                | At::Gaze
                | At::Tentacle
        );
        let skip = match b.aatyp {
            At::Kick => b.weapon.is_none(),
            at => matches!(at, At::Bite | At::Butt) || at_stng_to_weap,
        };
        if !skip {
            self.passive_obj(mon, b.weapon, Some(pattk), events);
        }
    }

    /// C `passive`'s kick that erodes her boots (one time in six with
    /// `seldom`), or blow that reaches what she hit with (`passive_obj`).
    // C: part of uhitm.c passive
    fn passive_erodes(
        &mut self,
        mon: ActorId,
        pattk: &Attack,
        b: Blow,
        kind: ErodeType,
        seldom: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if b.aatyp == At::Kick {
            let uarmf = self.worn().slot(WornMask::W_ARMF);
            if let Some(boots) = uarmf.filter(|_| !seldom || self.rn2(6) == 0) {
                let name = self.xname_observe(boots);
                self.erode_obj(boots, Some(&name), kind, EF_GREASE | EF_VERBOSE, events);
            }
        } else if reaches_weapon(b.aatyp) {
            self.passive_obj(mon, b.weapon, Some(pattk), events);
        }
    }

    /// C `passive`'s `AD_ACID` that splashes the hero.
    // not modelled: hliquid, a hallucinating hero's liquid (M8)
    // C: part of uhitm.c passive
    fn passive_acid(&mut self, mon: ActorId, tmp: i32, events: &mut Vec<GameEvent>) {
        // flags.verbose is on
        if self.blind() {
            say(
                events,
                Messages::engulf_line(EngulfLine::Splashed, self.locale),
            );
        } else {
            let view = self.monster_view(mon);
            say(events, &Messages::splashed_by_acid(&view, self.locale));
        }
        if !self.acid_resistance() {
            self.mdamageu(mon, tmp, events);
            self.monstunseesu(M_SEEN_ACID);
        } else {
            self.monstseesu(M_SEEN_ACID);
        }
        if self.rn2(30) == 0 {
            self.erode_armor(self.player_id, ErodeType::Corrode, events);
        }
    }

    /// C `passive`'s `AD_STON` of a blow that hit: an unprotected touch
    /// turns the hero to stone. True when it did.
    // C: part of uhitm.c passive
    fn passive_stones(&mut self, mon: ActorId, b: Blow, events: &mut Vec<GameEvent>) -> bool {
        let mut protector = attk_protection(b.aatyp);
        // hero using monsters' AT_MAGC attack is hitting hand to hand
        // rather than casting a spell
        if b.aatyp == At::Magic {
            protector = WornMask::W_ARMG.bits();
        }
        let worn = |w: &Self, m: WornMask| w.worn().slot(m).is_some();
        let (gloves, boots, helm, cloak) = (
            worn(self, WornMask::W_ARMG),
            worn(self, WornMask::W_ARMF),
            worn(self, WornMask::W_ARMH),
            worn(self, WornMask::W_ARMC),
        );
        let bare = protector == 0 // no protection
            || (protector == WornMask::W_ARMG.bits()
                && !gloves
                && self.uwep().is_none()
                && !b.wep_was_destroyed)
            || (protector == WornMask::W_ARMF.bits() && !boots)
            || (protector == WornMask::W_ARMH.bits() && !helm)
            || (protector == (WornMask::W_ARMC | WornMask::W_ARMG).bits() && (!cloak || !gloves));
        if bare && !self.stone_resistance() && !self.stone_golem_instead(events) {
            let rec = self.arena.actors[mon].clone();
            self.done_in_by(&rec, EndHow::Stoning, events); // "You turn to stone..."
            return true;
        }
        false
    }

    /// C `passive`'s second switch, what a living, uncancelled monster's
    /// passive attack does two times in three.
    // shieldeff only animates the display
    // C: part of uhitm.c passive
    fn passive_alive(
        &mut self,
        mon: ActorId,
        ptr: &MonsterDef,
        pattk: &Attack,
        tmp: i32,
        events: &mut Vec<GameEvent>,
    ) {
        let near = self.monnear(mon, self.hero_coord());
        let line = |w: &Self, l: EngulfLine| Messages::engulf_line(l, w.locale);
        match pattk.ad {
            DamageType::Paralyze if ptr.id == Some(Pm::FLOATING_EYE) => {
                self.passive_eye(mon, tmp, events);
            }
            DamageType::Paralyze if self.free_action() => {
                say(events, Messages::momentarily_stiffen(self.locale));
            }
            DamageType::Paralyze => {
                let whom = self.mon_nam(&self.arena.actors[mon]);
                say(events, &Messages::frozen_by(Some(&whom), self.locale));
                self.nomul_wake(tmp as u32, true);
                // set gm.multi_reason; 3.6.x used "frozen by a monster"
                self.dynamic_multi_reason(mon, "frozen", false);
                self.exercise(Attr::Dex, false, events);
            }
            DamageType::Cold if near => self.passive_chills(mon, tmp, events),
            DamageType::Stun if !self.stunned() => {
                self.make_stunned(tmp as u32, true, events);
            }
            DamageType::Fire if near => {
                if self.fire_resistance() {
                    say(events, line(self, EngulfLine::MildlyWarm));
                    self.monstseesu(M_SEEN_FIRE);
                    self.ugolemeffects(AD_FIRE, tmp, events);
                    return;
                }
                self.monstunseesu(M_SEEN_FIRE);
                say(events, line(self, EngulfLine::VeryHot));
                self.mdamageu(mon, tmp, events);
            }
            DamageType::Elec => {
                if self.shock_resistance() {
                    say(events, line(self, EngulfLine::MildTingle));
                    self.monstseesu(M_SEEN_ELEC);
                    self.ugolemeffects(AD_ELEC, tmp, events);
                    return;
                }
                self.monstunseesu(M_SEEN_ELEC);
                say(events, line(self, EngulfLine::Jolted));
                self.mdamageu(mon, tmp, events);
            }
            _ => {}
        }
    }

    /// C `passive`'s `AD_COLD` of a monster next to the hero: it chills her
    /// and grows stronger with her heat, and may split.
    // C: part of uhitm.c passive
    fn passive_chills(&mut self, mon: ActorId, tmp: i32, events: &mut Vec<GameEvent>) {
        if self.cold_resistance() {
            say(
                events,
                Messages::engulf_line(EngulfLine::MildChill, self.locale),
            );
            self.monstseesu(M_SEEN_COLD);
            self.ugolemeffects(AD_COLD, tmp, events);
            return;
        }
        self.monstunseesu(M_SEEN_COLD);
        say(
            events,
            Messages::engulf_line(EngulfLine::VeryCold, self.locale),
        );
        self.mdamageu(mon, tmp, events);
        // monster gets stronger with your heat!
        let heal = (tmp + self.rn2(2) as i32) / 2;
        self.healmon(mon, heal, (tmp + 1) / 2);
        let m = &self.arena.actors[mon];
        if m.max_hp as i64 > (i64::from(m.level) + 1) * 8 {
            self.split_mon(mon, Some(self.player_id), false, events);
        }
    }

    /// C `passive`'s floating eye: one that sees freezes the hero who sees
    /// it, unless her reflection, hallucination or free action helps.
    // C: part of uhitm.c passive
    fn passive_eye(&mut self, mon: ActorId, tmp: i32, events: &mut Vec<GameEvent>) {
        if !self.canseemon(&self.arena.actors[mon]) {
            return;
        }
        let view = self.monster_view(mon);
        if !self.arena.actors[mon].mon.mcansee {
            say(events, &Messages::cannot_defend_itself(&view, self.locale));
            if self.rn2(500) == 0 {
                self.change_luck(-1);
            }
            return;
        }
        let whose = Messages::whose_gaze(&view, self.locale);
        if self.ureflects("%s gaze is reflected by your %s.", Some(&whose), events) {
            // the gaze comes back
        } else if self.hallucination() && self.rn2(4) != 0 {
            let rather = self.rn2(2) != 0;
            let stupefied = self.rn2(2) != 0;
            say(
                events,
                &Messages::looks_numb(&view, rather, stupefied, self.locale),
            );
        } else if self.free_action() {
            say(events, &Messages::frozen_by_gaze(&view, true, self.locale));
        } else {
            say(events, &Messages::frozen_by_gaze(&view, false, self.locale));
            let long = !(self.acurr(Attr::Wis) > 12 || self.rn2(4) != 0);
            self.nomul_wake(if long { 127 } else { tmp as u32 }, true);
            // set gm.multi_reason; 3.6.x used "frozen by a monster's gaze"
            self.dynamic_multi_reason(mon, "frozen", true);
        }
    }

    /// C `passive_obj(mon, obj, mattk)`: `mon`'s passive attack `mattk`
    /// (`None`: its own) erodes or drains what the hero hit it with: `obj`,
    /// or (`None`) her weapon or, against disenchanting, her gloves.
    // not modelled: update_inventory (display)
    // C: uhitm.c passive_obj
    pub fn passive_obj(
        &mut self,
        mon: ActorId,
        obj: Option<ItemId>,
        mattk: Option<&Attack>,
        events: &mut Vec<GameEvent>,
    ) {
        let rules = Arc::clone(&self.ruleset);
        let ptr = rules.monster_for_actor(&self.arena.actors[mon]);
        // if caller hasn't specified an object, use uwep, uswapwep or uarmg
        let obj = obj.or_else(|| {
            let swap = self
                .uswapwep()
                .filter(|_| self.worn().twoweap() && self.rn2(2) == 0);
            let obj = swap.or_else(|| self.uwep());
            let ench = mattk.is_some_and(|a| a.ad == DamageType::Disenchant);
            obj.or_else(|| self.worn().slot(WornMask::W_ARMG).filter(|_| ench))
        });
        let Some(obj) = obj else {
            return;
        };
        // if caller hasn't specified an attack, find one
        let Some(mattk) = mattk
            .copied()
            .or_else(|| ptr.and_then(|p| first_none_slot(p, false)))
        else {
            return;
        };
        let mcan = self.arena.actors[mon].is_cancelled;
        let (kind, flags) = match mattk.ad {
            DamageType::Fire => {
                let steam = ptr.and_then(|p| p.id) == Some(Pm::STEAM_VORTEX);
                if self.rn2(6) != 0 || mcan || steam {
                    return;
                }
                (ErodeType::Burn, 0)
            }
            DamageType::Acid if self.rn2(6) == 0 => (ErodeType::Corrode, EF_GREASE),
            DamageType::Rust if !mcan => (ErodeType::Rust, EF_GREASE),
            DamageType::Corrode if !mcan => (ErodeType::Corrode, EF_GREASE),
            DamageType::Disenchant if !mcan => {
                let carried =
                    self.arena.items[obj].location == ItemLocation::CarriedBy(self.player_id);
                let it = &self.arena.items[obj];
                let shows = it.obj.known || it.class == ItemClass::Armor;
                if self.drain_item(Some(obj), true, events) && carried && shows {
                    let seem = self.yobjnam2_observe(obj, Some("seem"));
                    say(events, &Messages::seems_less_effective(&seem, self.locale));
                }
                return;
            }
            _ => return,
        };
        self.erode_obj(obj, None, kind, flags, events);
    }
}
