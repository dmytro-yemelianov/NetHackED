//! A blow with an artifact: its brand, its bane, beheading and the draining
//! of life (C artifact.c `artifact_hit`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::artifacts::{SPFX_BEHEAD, SPFX_DRLI};
use nethacked_data::mondata::{amorphous, bigmonst, has_head, noncorporeal, nonliving};
use nethacked_data::MonsterSpeciesId as Pm;
use nethacked_i18n::grammar::the;
use nethacked_i18n::{ArtiBlow, Brand, Messages};
use nethacked_types::DamageType;

use crate::events::GameEvent;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

/// C `FATAL_DAMAGE_MODIFIER`: enough that no armor class saves the hero.
const FATAL_DAMAGE_MODIFIER: i32 = 200;
/// C `MB_MAX_DIEROLL`: rolls above this aren't magical.
const MB_MAX_DIEROLL: i32 = 8;

/// The parties of one blow, C's `magr`, `mdef`, `otmp`, `dieroll` and `vis`.
#[derive(Debug, Clone, Copy)]
pub(super) struct ArtiHit {
    pub(super) magr: Option<ActorId>,
    pub(super) mdef: ActorId,
    pub(super) otmp: ItemId,
    pub(super) dieroll: i32,
    pub(super) vis: bool,
    pub(super) youattack: bool,
    pub(super) youdefend: bool,
}

/// The damage types of the brands.
const BRANDS: [DamageType; 4] = [
    DamageType::Fire,
    DamageType::Cold,
    DamageType::Elec,
    DamageType::MagicMissile,
];

impl SimulationWorld {
    /// C `artifact_hit(magr, mdef, otmp, &dmg, dieroll)`: the special damage
    /// of an artifact weapon. Whether it told the blow itself. `magr` is
    /// `None` for what falls on the hero.
    // C: artifact.c artifact_hit
    pub(crate) fn artifact_hit(
        &mut self,
        magr: Option<ActorId>,
        mdef: ActorId,
        otmp: ItemId,
        dmg: &mut i32,
        dieroll: i32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let you = self.player_id;
        let (youattack, youdefend) = (magr == Some(you), mdef == you);
        let seen = |w: &Self, m: ActorId| w.cansee(w.arena.actors[m].coord);
        let vis = magr.is_some_and(|m| !youattack && seen(self, m))
            || (!youdefend && seen(self, mdef))
            || (youattack && self.engulfing_u(mdef) && !self.blind());
        let hit = ArtiHit {
            magr,
            mdef,
            otmp,
            dieroll,
            vis,
            youattack,
            youdefend,
        };
        let (dbon, applies) = self.spec_dbon(otmp, mdef, *dmg);
        *dmg += dbon;
        if youattack && youdefend {
            return false; // impossible("attacking yourself with weapon?")
        }
        for ad in BRANDS {
            if self.attacks(ad, otmp) {
                return self.brand_hit(hit, ad, applies, dmg, events);
            }
        }
        if self.attacks(DamageType::Stun, otmp) && dieroll <= MB_MAX_DIEROLL {
            return self.mb_hit(hit, applies, dmg, events);
        }
        if !applies {
            // since damage bonus didn't apply, nothing more to do; no
            // further attacks have side-effects on inventory
            return false;
        }
        if self.spec_ability(otmp, SPFX_BEHEAD) {
            let jabberwock = (self.mdat(mdef)).is_some_and(|d| d.id == Some(Pm::JABBERWOCK));
            if self.is_art(Some(otmp), "ART_TSURUGI_OF_MURAMASA") && dieroll == 1 {
                return self.tsurugi_cuts(hit, dmg, events);
            }
            if self.is_art(Some(otmp), "ART_VORPAL_BLADE") && (dieroll == 1 || jabberwock) {
                return self.vorpal_beheads(hit, dmg, events);
            }
        }
        if self.spec_ability(otmp, SPFX_DRLI) {
            return match youdefend {
                true => self.arti_drains_hero(hit, events),
                false => self.arti_drains_mon(hit, dmg, events),
            };
        }
        false
    }

    /// Whom `blow` strikes as the hero reads it: `None` for herself.
    pub(super) fn hittee(&self, hit: ArtiHit) -> Option<String> {
        (!hit.youdefend).then(|| self.mon_nam(&self.arena.actors[hit.mdef]))
    }

    /// A line about whom the artifact strikes.
    fn say_arti(&self, hit: ArtiHit, blow: ArtiBlow<'_>, events: &mut Vec<GameEvent>) {
        let whom = self.hittee(hit);
        say(
            events,
            &Messages::artifact_blow(blow, whom.as_deref(), self.locale),
        );
    }

    /// The four basic attacks: fire, cold, shock and missiles.
    // C: artifact.c artifact_hit
    fn brand_hit(
        &mut self,
        hit: ArtiHit,
        ad: DamageType,
        applies: bool,
        dmg: &mut i32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // feel the effect even if not seen
        let realizes_damage =
            hit.youdefend || hit.vis || (hit.youattack && self.plight.ustuck == Some(hit.mdef));
        let water = self
            .mdat(hit.mdef)
            .is_some_and(|d| d.id == Some(Pm::WATER_ELEMENTAL));
        let brand = match ad {
            DamageType::Fire if water => Brand::Vaporizes,
            DamageType::Fire => Brand::Fire,
            DamageType::Cold => Brand::Cold,
            DamageType::Elec => Brand::Shock,
            _ => Brand::Missiles,
        };
        if realizes_damage {
            self.say_arti(hit, ArtiBlow::Brand(brand, applies), events);
        }
        if ad == DamageType::Elec && applies {
            self.wake_nearto(self.arena.actors[hit.mdef].coord, 4 * 4, events);
        }
        let odds = match ad {
            DamageType::MagicMissile => return realizes_damage,
            DamageType::Elec => 5,
            _ => 4,
        };
        if self.rn2(odds) == 0 {
            let itemdmg = self.destroy_items(hit.mdef, ad, *dmg, events);
            if !hit.youdefend {
                *dmg += itemdmg; // item destruction dmg
                if ad == DamageType::Fire {
                    let pack = self.arena.items_carried_by(hit.mdef);
                    self.ignite_items(&pack, events);
                }
            }
        }
        if ad == DamageType::Fire && hit.youdefend {
            self.burn_away_slime(events);
        }
        realizes_damage
    }

    /// C `2 * hp + FATAL_DAMAGE_MODIFIER`.
    fn fatal_damage(&self, mdef: ActorId) -> i32 {
        2 * self.arena.actors[mdef].hp as i32 + FATAL_DAMAGE_MODIFIER
    }

    /// The Tsurugi of Muramasa on a roll of 1: "The razor-sharp blade cuts
    /// the jackal in half!"
    // C: artifact.c artifact_hit
    fn tsurugi_cuts(&mut self, hit: ArtiHit, dmg: &mut i32, events: &mut Vec<GameEvent>) -> bool {
        if hit.youattack && self.engulfing_u(hit.mdef) {
            self.say_arti(hit, ArtiBlow::SlicesOpen, events);
            *dmg = self.fatal_damage(hit.mdef);
            return true;
        }
        // allow normal cutworm() call to add extra damage
        if !hit.youdefend && self.attack.notonhead {
            return false;
        }
        if self.mdat(hit.mdef).is_some_and(bigmonst) {
            let who = hit.magr.filter(|_| !hit.youattack);
            let who =
                who.map(|m| nethacked_i18n::monnam::monnam_cap(&self.monster_view(m), self.locale));
            if hit.youattack {
                self.say_arti(hit, ArtiBlow::YouSliceDeeply, events);
            } else if hit.youdefend || hit.vis {
                self.say_arti(hit, ArtiBlow::CutsDeeply(who.as_deref()), events);
            }
            *dmg *= 2;
            return true;
        }
        *dmg = self.fatal_damage(hit.mdef);
        self.say_arti(hit, ArtiBlow::CutsInHalf, events);
        self.observe_object(hit.otmp);
        true
    }

    /// Vorpal Blade on a roll of 1, or against the jabberwock.
    // C: artifact.c artifact_hit
    fn vorpal_beheads(&mut self, hit: ArtiHit, dmg: &mut i32, events: &mut Vec<GameEvent>) -> bool {
        if hit.youattack && self.engulfing_u(hit.mdef) {
            return false;
        }
        let Some(ptr) = self.mdat(hit.mdef) else {
            return false;
        };
        let bodiless = noncorporeal(ptr) || amorphous(ptr);
        let neck = crate::trap::parts::mbodypart(ptr, Part::Neck);
        let headless =
            !has_head(ptr) || (!hit.youdefend && (self.attack.notonhead || self.plight.uswallow));
        if headless {
            let told = hit.youattack || hit.youdefend || hit.vis;
            if hit.youattack {
                self.say_arti(hit, ArtiBlow::YouMissWildly, events);
            } else if told {
                let who = hit.magr.map(|m| self.mon_nam(&self.arena.actors[m]));
                self.say_arti(hit, ArtiBlow::MissesWildly(who.as_deref()), events);
            }
            *dmg = 0;
            return told;
        }
        if bodiless {
            self.say_arti(hit, ArtiBlow::SlicesThrough(neck), events);
            return true;
        }
        *dmg = self.fatal_damage(hit.mdef);
        let decapitates = self.rn2(2) == 1; // ROLL_FROM(behead_msg)
        self.say_arti(hit, ArtiBlow::Beheads { decapitates }, events);
        if !hit.youdefend && self.hallucination() && !self.hero_female() {
            say(events, Messages::good_job_henry(self.locale));
        }
        self.observe_object(hit.otmp);
        true
    }

    /// "The black blade" of Stormbringer (`None`), or the artifact's name.
    fn drainer(&mut self, otmp: ItemId) -> Option<String> {
        // distant_name for possible side-effects even if the result won't
        // be printed
        let name = self.distant_name(otmp, nethacked_i18n::objnam::xname);
        (!self.is_art(Some(otmp), "ART_STORMBRINGER")).then(|| the(&name))
    }

    /// Stormbringer and the Staff of Aesculapius take a level of a monster;
    /// the attacker gets half of its life.
    // C: artifact.c artifact_hit
    fn arti_drains_mon(
        &mut self,
        hit: ArtiHit,
        dmg: &mut i32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let force = self.mdat(hit.mdef).is_some_and(nonliving);
        let mut drain = self.monhp_per_lvl(hit.mdef) as i32;
        let m = &self.arena.actors[hit.mdef];
        let (m_lev, mhpmax) = (m.level as i32, m.max_hp as i32);
        // stop draining HP if it drops too low (still drains level; also
        // caller still inflicts regular weapon damage)
        if mhpmax - drain <= m_lev {
            drain = (mhpmax - (m_lev + 1)).max(0);
        }
        if hit.vis {
            let by = self.drainer(hit.otmp);
            let by = by.as_deref();
            self.say_arti(hit, ArtiBlow::Draws { by, force }, events);
        }
        if m_lev == 0 {
            // losing a level when at 0 is fatal
            *dmg = self.fatal_damage(hit.mdef);
        } else {
            *dmg += drain;
            let m = &mut self.arena.actors[hit.mdef];
            m.max_hp = (mhpmax - drain) as u32;
            m.level -= 1;
        }
        if drain > 0 {
            // drain: was target's damage, now heal attacker by half
            let gain = (drain + 1) / 2;
            match hit.magr {
                Some(magr) if !hit.youattack => {
                    self.healmon(magr, gain, 0);
                }
                _ => self.healup(gain, 0, false, false, events),
            }
        }
        hit.vis
    }

    /// Stormbringer and the Staff of Aesculapius take a level of the hero.
    // C: artifact.c artifact_hit
    fn arti_drains_hero(&mut self, hit: ArtiHit, events: &mut Vec<GameEvent>) -> bool {
        let you = self.player_id;
        let oldhpmax = self.uhp().1;
        let force = self.mdat(you).is_some_and(nonliving);
        if self.blind() {
            let unholy = self.is_art(Some(hit.otmp), "ART_STORMBRINGER");
            self.say_arti(hit, ArtiBlow::DrainFelt { unholy, force }, events);
        } else {
            let by = self.drainer(hit.otmp);
            let by = by.as_deref();
            self.say_arti(hit, ArtiBlow::Draws { by, force }, events);
        }
        self.losexp(Some("life drainage"), events);
        if let Some(magr) = hit.magr {
            let m = &self.arena.actors[magr];
            if m.hp < m.max_hp {
                let lost = (oldhpmax - self.uhp().1).abs();
                self.healmon(magr, (lost + 1) / 2, 0);
            }
        }
        true
    }
}
