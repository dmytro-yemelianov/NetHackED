//! What the spells call outside mcastu.c: zap.c `mon_spell_hits_spot`,
//! do_wear.c `destroy_arm` and `obj_erode_type`, attrib.c `minuhpmax`,
//! `setuhpmax` and `adjuhploss`.

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::ac::ArmorSlot;
use nethacked_types::{Coord, DamageType};

use crate::elements::{ErodeResult, ErodeType, EF_DESTROY, EF_PAY};
use crate::events::GameEvent;
use crate::ray::zt_spell;
use crate::world::SimulationWorld;

/// C `AD_xxxx - 1`, the `ZT_xxxx` of a basic damage type (`AD_MAGM` 1 to
/// `AD_ACID` 8, monattk.h).
fn zt_typ(adtyp: DamageType) -> Option<i32> {
    Some(match adtyp {
        DamageType::MagicMissile => 0,
        DamageType::Fire => 1,
        DamageType::Cold => 2,
        DamageType::Sleep => 3,
        DamageType::Disintegrate => 4,
        DamageType::Elec => 5,
        DamageType::DrainStr => 6,
        DamageType::Acid => 7,
        _ => return None,
    })
}

impl SimulationWorld {
    /// C `mon_spell_hits_spot(caster, adtyp, x, y)` (zap.c:5501): a spell
    /// of flames, frost or missiles hits the spot: an engraving is
    /// clobbered, and items and terrain take it.
    // C: zap.c mon_spell_hits_spot
    pub(crate) fn mon_spell_hits_spot(
        &mut self,
        _caster: ActorId,
        adtyp: DamageType,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) {
        // "shower of missiles" or "acid rain": thoroughly clobber an engraving
        if matches!(adtyp, DamageType::MagicMissile | DamageType::Acid) {
            if let Some(len) = self.level.engravings.get(&at).map(|e| e.text.len() as u32) {
                let cnt = len + self.d(6, 6);
                events.extend(self.wipe_engr_at(at, cnt, true));
            }
        }
        // hit items and/or terrain
        // (an unsupported type is C's impossible())
        if let Some(zt) = zt_typ(adtyp) {
            // C passes `&shopdummy`: a monster's spell is never on the hero's bill
            self.zap_over_floor(at, -zt_spell(zt), &mut false, true, None, events);
        }
    }

    /// C `obj_erode_type(otmp)` (do_wear.c:3260): the erosion that can apply.
    // C: do_wear.c obj_erode_type
    fn obj_erode_type(&self, otmp: ItemId) -> Option<ErodeType> {
        let d = self.damageable(self.arena.items[otmp].class, self.otyp(otmp));
        if d.flammable {
            Some(ErodeType::Burn)
        } else if d.rustprone {
            Some(ErodeType::Rust)
        } else if d.crackable {
            // not modelled: ERODE_CRACK, cracked glass armor (M7)
            None
        } else if d.rottable {
            Some(ErodeType::Rot)
        } else if d.corrodeable {
            Some(ErodeType::Corrode)
        } else {
            None
        }
    }

    /// C `destroy_arm()` (do_wear.c:3278): one to four hits erode worn
    /// armor; one hit when most eroded destroys it. True when any changed.
    // C: do_wear.c destroy_arm
    pub(crate) fn destroy_arm(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let hits = self.rn2(4) + 1;
        // gather worn armor; include non-erodeable ones
        let slots = [
            ArmorSlot::Suit,
            ArmorSlot::Cloak,
            ArmorSlot::Helmet,
            ArmorSlot::Shield,
            ArmorSlot::Gloves,
            ArmorSlot::Boots,
            ArmorSlot::Shirt,
        ];
        let armors: Vec<ItemId> = slots.iter().filter_map(|&s| self.worn_in(s)).collect();
        if armors.is_empty() {
            return false;
        }
        let mut ret = false;
        for _ in 0..hits {
            let otmp = armors[self.rn2(armors.len() as u32) as usize];
            let (item, otyp) = (&self.arena.items[otmp], self.otyp(otmp));
            let damageable = self.damageable(item.class, otyp).any();
            if !(self.erosion_matters(item.class, otyp) && damageable && !item.proofed) {
                continue;
            }
            let Some(erosion) = self.obj_erode_type(otmp) else {
                continue;
            };
            let name = self.xname_observe(otmp);
            let flags = EF_DESTROY | EF_PAY;
            let r = self.erode_obj(otmp, Some(&name), erosion, flags, events);
            ret |= r != ErodeResult::Nothing;
            if r == ErodeResult::Destroyed {
                break;
            }
        }
        if ret {
            self.stop_occupation(events);
        }
        ret
    }

    /// C `minuhpmax(altmin)` (attrib.c:1147): the least `uhpmax` may drop to.
    // C: attrib.c minuhpmax
    pub(crate) fn minuhpmax(&self, altmin: i32) -> i32 {
        let level = self
            .arena
            .actors
            .get(self.player_id)
            .map_or(1, |p| p.level as i32);
        level.max(altmin.max(1))
    }

    /// C `setuhpmax(newmax, even_when_polyd)` (attrib.c:1157): `u.uhpmax`,
    /// or `u.mhmax` when polymorphed, and the HP within it.
    // C: attrib.c setuhpmax
    pub(crate) fn setuhpmax(&mut self, newmax: i32, even_when_polyd: bool) {
        if self.hero.polymorph.is_none() || even_when_polyd {
            let (hp, max) = self.uhp();
            if newmax != max && newmax > self.plight.uhppeak {
                self.plight.uhppeak = newmax;
            }
            self.set_uhp(hp, newmax);
        } else if let Some(p) = self.arena.actors.get_mut(self.player_id) {
            p.max_hp = newmax.max(0) as u32;
            p.hp = p.hp.min(p.max_hp);
        }
    }

    /// C `adjuhploss(loss, olduhp)` (attrib.c:1182): pending damage less
    /// what a lower maximum already took.
    // C: attrib.c adjuhploss
    pub(crate) fn adjuhploss(&self, mut loss: i32, olduhp: i32) -> i32 {
        let hp = if self.hero.polymorph.is_none() {
            self.uhp().0
        } else {
            self.arena
                .actors
                .get(self.player_id)
                .map_or(0, |p| p.hp as i32)
        };
        if hp < olduhp {
            loss -= olduhp - hp;
        }
        loss.max(1)
    }
}
