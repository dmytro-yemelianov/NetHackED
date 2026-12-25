//! C zap.c `zhitu`: a ray that strikes the hero.

use nethacked_data::attack_tables::{
    zaptype, ZT_ACID, ZT_COLD, ZT_DEATH, ZT_FIRE, ZT_LIGHTNING, ZT_MAGIC_MISSILE, ZT_POISON_GAS,
    ZT_SLEEP,
};
use nethacked_data::mondata;
use nethacked_i18n::{Messages, ZhituLine};
use nethacked_types::{Coord, DamageType, ItemClass};

use super::zt_breath;
use crate::attributes::Attr;
use crate::elements::ErodeType;
use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::monmove::lined::{
    M_SEEN_ACID, M_SEEN_COLD, M_SEEN_DISINT, M_SEEN_ELEC, M_SEEN_FIRE, M_SEEN_MAGR, M_SEEN_SLEEP,
};
use crate::polyself::{AD_COLD, AD_ELEC, AD_FIRE};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `zhitu(type, nd, fltxt, sx, sy)` (zap.c:4401): the ray of `kind`
    /// and `nd` dice strikes the hero; `fltxt` names it for her death.
    // shieldeff only animates the display
    // C: zap.c zhitu
    pub fn zhitu(
        &mut self,
        kind: i32,
        nd: i32,
        fltxt: &str,
        _at: Coord,
        events: &mut Vec<GameEvent>,
    ) {
        let abstyp = zaptype(kind);
        let nd = nd.max(0) as u32;
        let dam = match abstyp % 10 {
            ZT_MAGIC_MISSILE => self.zhitu_missiles(nd, events),
            ZT_FIRE => self.zhitu_fire(nd, events),
            ZT_COLD => self.zhitu_cold(nd, events),
            ZT_SLEEP => {
                if self.sleep_resistance() {
                    self.zhitu_says(ZhituLine::NotSleepy, events);
                    self.monstseesu(M_SEEN_SLEEP);
                } else {
                    self.monstunseesu(M_SEEN_SLEEP);
                    let turns = self.d(nd, 25); // sleep ray
                    self.fall_asleep(turns, true, events);
                }
                0
            }
            ZT_DEATH => {
                if self.zhitu_death(abstyp, fltxt, events) {
                    return; // lifesaved
                }
                0
            }
            ZT_LIGHTNING => self.zhitu_lightning(nd, events),
            ZT_POISON_GAS => {
                let a_dex = crate::progress::A_DEX; // zap.c:4526
                self.poisoned(
                    ("blast", ""),
                    (a_dex, "poisoned blast"),
                    (15, false),
                    events,
                );
                0
            }
            ZT_ACID => self.zhitu_acid(nd, events),
            _ => 0,
        };
        self.zhitu_losehp(kind, abstyp, dam, fltxt, events);
    }

    fn zhitu_says(&mut self, line: ZhituLine, events: &mut Vec<GameEvent>) {
        say(events, Messages::zhitu_line(line, self.locale));
    }

    /// `zhitu`'s magic missile (zap.c:4410).
    fn zhitu_missiles(&mut self, nd: u32, events: &mut Vec<GameEvent>) -> i32 {
        if self.antimagic() {
            self.zhitu_says(ZhituLine::MissilesBounce, events);
            self.monstseesu(M_SEEN_MAGR);
            return 0;
        }
        let dam = self.d(nd, 6) as i32;
        self.exercise(Attr::Str, false, events);
        self.monstunseesu(M_SEEN_MAGR);
        dam
    }

    /// `zhitu`'s fire (zap.c:4421).
    fn zhitu_fire(&mut self, nd: u32, events: &mut Vec<GameEvent>) -> i32 {
        let orig_dam = self.d(nd, 6) as i32;
        let mut dam = 0;
        if self.fire_resistance() {
            self.zhitu_says(ZhituLine::NotHot, events);
            self.monstseesu(M_SEEN_FIRE);
            self.ugolemeffects(AD_FIRE, orig_dam, events);
        } else {
            dam = orig_dam;
            self.monstunseesu(M_SEEN_FIRE);
        }
        self.burn_away_slime(events);
        if self.burnarmor(self.player_id, events) {
            // "body hit"
            if self.rn2(3) == 0 {
                self.destroy_items(self.player_id, DamageType::Fire, orig_dam, events);
            }
            if self.rn2(3) == 0 {
                let invent = self.invent();
                self.ignite_items(&invent, events);
            }
        }
        dam
    }

    /// `zhitu`'s cold (zap.c:4440).
    fn zhitu_cold(&mut self, nd: u32, events: &mut Vec<GameEvent>) -> i32 {
        let orig_dam = self.d(nd, 6) as i32;
        let mut dam = 0;
        if self.cold_resistance() {
            self.zhitu_says(ZhituLine::NotCold, events);
            self.monstseesu(M_SEEN_COLD);
            self.ugolemeffects(AD_COLD, orig_dam, events);
        } else {
            dam = orig_dam;
            self.monstunseesu(M_SEEN_COLD);
        }
        if self.rn2(3) == 0 {
            self.destroy_items(self.player_id, DamageType::Cold, orig_dam, events);
        }
        dam
    }

    /// `zhitu`'s death ray and disintegration (zap.c:4463-4508): whether
    /// it killed the hero (`done(DIED)`, from which life saving returns).
    // not modelled: u.ugrave_arise, no corpse in the bones (M8)
    fn zhitu_death(&mut self, abstyp: i32, fltxt: &str, events: &mut Vec<GameEvent>) -> bool {
        use nethacked_core::ac::ArmorSlot;
        if abstyp == zt_breath(ZT_DEATH) {
            let disn_prot = self.inventory_resistance_check(DamageType::Disintegrate) != 0;
            if self.disint_resistance() {
                self.zhitu_says(ZhituLine::NotDisintegrated, events);
                self.monstseesu(M_SEEN_DISINT);
                return false;
            } else if disn_prot {
                return false;
            }
            self.monstunseesu(M_SEEN_DISINT);
            if let Some(uarms) = self.worn_in(ArmorSlot::Shield) {
                // destroy shield; other possessions are safe
                self.disintegrate_arm(Some(uarms), events);
                return false;
            } else if let Some(uarm) = self.worn_in(ArmorSlot::Suit) {
                // destroy suit; if present, cloak goes too
                if let Some(uarmc) = self.worn_in(ArmorSlot::Cloak) {
                    self.disintegrate_arm(Some(uarmc), events);
                }
                self.disintegrate_arm(Some(uarm), events);
                return false;
            }
            // no shield or suit, you're dead; wipe out cloak and/or shirt in
            // case of life-saving or bones
            for slot in [ArmorSlot::Cloak, ArmorSlot::Shirt] {
                if let Some(arm) = self.worn_in(slot) {
                    self.disintegrate_arm(Some(arm), events);
                }
            }
        } else if self
            .youmonst_data()
            .is_some_and(|d| mondata::nonliving(d) || mondata::is_demon(d))
        {
            self.zhitu_says(ZhituLine::SeemUnaffected, events);
            return false;
        } else if self.antimagic() {
            self.monstseesu(M_SEEN_MAGR);
            self.zhitu_says(ZhituLine::NotAffected, events);
            return false;
        }
        self.monstunseesu(M_SEEN_MAGR);
        let out = self.end_game(EndHow::Died, Killer::an(fltxt));
        events.extend(out);
        true
    }

    /// `zhitu`'s lightning (zap.c:4510).
    fn zhitu_lightning(&mut self, nd: u32, events: &mut Vec<GameEvent>) -> i32 {
        let orig_dam = self.d(nd, 6) as i32;
        let mut dam = 0;
        if self.shock_resistance() {
            self.zhitu_says(ZhituLine::NotAffected, events);
            self.monstseesu(M_SEEN_ELEC);
            self.ugolemeffects(AD_ELEC, orig_dam, events);
        } else {
            dam = orig_dam;
            self.exercise(Attr::Con, false, events);
            self.monstunseesu(M_SEEN_ELEC);
        }
        if self.rn2(3) == 0 {
            self.destroy_items(self.player_id, DamageType::Elec, orig_dam, events);
        }
        dam
    }

    /// `zhitu`'s acid (zap.c:4528).
    // not modelled: hliquid, a hallucinating hero's other liquid (M8)
    fn zhitu_acid(&mut self, nd: u32, events: &mut Vec<GameEvent>) -> i32 {
        let mut dam = 0;
        if self.acid_resistance() {
            self.zhitu_says(ZhituLine::AcidNoHurt, events);
            self.monstseesu(M_SEEN_ACID);
        } else {
            self.zhitu_says(ZhituLine::AcidBurns, events);
            dam = self.d(nd, 6) as i32;
            self.exercise(Attr::Str, false, events);
            self.monstunseesu(M_SEEN_ACID);
        }
        // using two weapons at once makes both of them more vulnerable
        let twoweap = self.worn.twoweap();
        if self.rn2(if twoweap { 3 } else { 6 }) == 0 {
            let uwep = self.uwep();
            self.acid_damage(uwep, events);
        }
        if twoweap && self.rn2(3) == 0 {
            let uswapwep = self.uswapwep();
            self.acid_damage(uswapwep, events);
        }
        if self.rn2(6) == 0 {
            self.erode_armor(self.player_id, ErodeType::Corrode, events);
        }
        dam
    }

    /// `zhitu`'s end (zap.c:4555-4591): who caused the hero's death, and
    /// the damage, halved by Half_spell_damage for a wand or a spell.
    fn zhitu_losehp(
        &mut self,
        kind: i32,
        abstyp: i32,
        mut dam: i32,
        fltxt: &str,
        events: &mut Vec<GameEvent>,
    ) {
        // fire horn and frost horn get handled as wands by caller
        let horn = self.attack.current_wand.and_then(|o| self.oclass(o)) == Some(ItemClass::Tool);
        let verb = match abstyp {
            0..=9 if horn => "played",
            0..=9 => "zapped",
            10..=19 => "cast",
            20..=29 => "exhaled",
            _ => "imagined", // should never happen
        };
        let buzzer = self.attack.buzzer;
        let kbuf = if kind < 0 || (kind == 0 && buzzer.is_some()) {
            // if buzzer is None, kbuf ends up with just fltxt
            let kbuf = self.death_inflicted_by(fltxt, buzzer);
            // change "death inflicted by mon" to "death <verb> by mon"
            if buzzer.is_some() {
                kbuf.replacen("inflicted", verb, 1)
            } else {
                kbuf
            }
        } else {
            // not modelled: "itself" of a polymorphed neuter hero (M7)
            let uhim = if self.hero_female() { "her" } else { "him" };
            format!("{fltxt} {verb} by {uhim}self")
        };
        if dam != 0 && self.half_spell_damage() && abstyp < 20 {
            dam = (dam + 1) / 2;
        }
        self.losehp(dam, Killer::an(&kbuf), events);
    }
}
