//! The hero's properties (C `u.uprops[]`, `struct prop` in include/prop.h)
//! and C's `youprop.h` predicates over them. Monsters keep `Intrinsics`.

use std::collections::BTreeMap;

use nethacked_arena::ItemLocation;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::props::intrinsic::{INTRINSIC, I_SPECIAL, TIMEOUT};
use nethacked_data::{Prop, WornMask};
use nethacked_types::{BreathType, DamageType, ItemClass};
use serde::{Deserialize, Serialize};

use crate::world::SimulationWorld;

mod timeout;

/// C `struct prop` (include/prop.h): one property's three words.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PropWords {
    /// C `intrinsic`: the `TIMEOUT` count and the `FROM*` sources
    /// (`nethacked_data::props::intrinsic`).
    pub intrinsic: u32,
    /// C `extrinsic`: the [`WornMask`] bits of what confers it.
    pub extrinsic: u32,
    /// C `blocked`: what blocks it.
    pub blocked: u32,
}

/// C `u.uprops[]`: each property's words; one never set is all zero.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HeroProps(BTreeMap<Prop, PropWords>);

impl HeroProps {
    /// C `u.uprops[p]`.
    pub fn get(&self, p: Prop) -> PropWords {
        self.0.get(&p).copied().unwrap_or_default()
    }

    /// C `&u.uprops[p]`.
    pub fn get_mut(&mut self, p: Prop) -> &mut PropWords {
        self.0.entry(p).or_default()
    }
}

/// C `itimeout(val)`: a valid timeout, `0..=TIMEOUT`.
// C: potion.c itimeout
fn itimeout(val: i64) -> u32 {
    val.clamp(0, i64::from(TIMEOUT)) as u32
}

/// The property of a C `H<name>` as attrib.c's `*_abil[]` tables spell it
/// (lower case), or of an old `Intrinsics` field the corpse table names.
pub(crate) fn prop_named(name: &str) -> Option<Prop> {
    Some(match name {
        "fire_resistance" => Prop::FireRes,
        "cold_resistance" => Prop::ColdRes,
        "sleep_resistance" => Prop::SleepRes,
        "shock_resistance" => Prop::ShockRes,
        "poison_resistance" => Prop::PoisonRes,
        "see_invisible" => Prop::SeeInvis,
        "telepathy" => Prop::Telepat,
        "stealth" => Prop::Stealth,
        "fast" => Prop::Fast,
        "searching" => Prop::Searching,
        "warning" => Prop::Warning,
        "infravision" => Prop::Infravision,
        "teleport_control" => Prop::TeleportControl,
        _ => return None,
    })
}

/// `youprop.h` predicates of the form `(H<name> || E<name>)`, each named
/// for its C macro.
macro_rules! intrinsic_or_extrinsic {
    ($($c:ident $name:ident => $prop:ident;)*) => {
        $(
            #[doc = concat!("C `", stringify!($c), "` (youprop.h): from any source.")]
            pub fn $name(&self) -> bool {
                self.h_or_e(Prop::$prop)
            }
        )*
    };
}

impl SimulationWorld {
    /// C `u.uprops[p]`.
    pub fn uprop(&self, p: Prop) -> PropWords {
        self.hero_props.get(p)
    }

    fn h_or_e(&self, p: Prop) -> bool {
        let w = self.uprop(p);
        w.intrinsic != 0 || w.extrinsic != 0
    }

    /// C `(H<name> || E<name>) && !B<name>`.
    fn unblocked(&self, p: Prop) -> bool {
        self.h_or_e(p) && self.uprop(p).blocked == 0
    }

    /// C `H<p> |= from_bits`: `FROMOUTSIDE`, `FROMEXPER`, `FROMRACE` or
    /// `FROMFORM` (`nethacked_data::props::intrinsic`).
    pub fn set_intrinsic(&mut self, p: Prop, from_bits: u32) {
        self.hero_props.get_mut(p).intrinsic |= from_bits;
    }

    /// C `H<p> &= ~from_bits`.
    pub fn clear_intrinsic(&mut self, p: Prop, from_bits: u32) {
        self.hero_props.get_mut(p).intrinsic &= !from_bits;
    }

    /// C `set_itimeout(&H<p>, val)`: the timeout becomes `val` (held to
    /// `0..=TIMEOUT`); the source bits stay.
    // C: potion.c set_itimeout
    pub fn set_itimeout(&mut self, p: Prop, val: i64) {
        let h = &mut self.hero_props.get_mut(p).intrinsic;
        *h = (*h & !TIMEOUT) | itimeout(val);
    }

    /// C `incr_itimeout(&H<p>, n)`.
    // C: potion.c incr_itimeout, itimeout_incr
    pub fn incr_itimeout(&mut self, p: Prop, n: i32) {
        let old = i64::from(self.uprop(p).intrinsic & TIMEOUT);
        self.set_itimeout(p, old + i64::from(n));
    }

    intrinsic_or_extrinsic! {
        // C: youprop.h Cold_resistance
        Cold_resistance cold_resistance => ColdRes;
        // C: youprop.h Sleep_resistance
        Sleep_resistance sleep_resistance => SleepRes;
        // C: youprop.h Disint_resistance
        Disint_resistance disint_resistance => DisintRes;
        // C: youprop.h Shock_resistance
        Shock_resistance shock_resistance => ShockRes;
        // C: youprop.h Poison_resistance
        Poison_resistance poison_resistance => PoisonRes;
        // C: youprop.h Drain_resistance
        Drain_resistance drain_resistance => DrainRes;
        // C: youprop.h Antimagic
        Antimagic antimagic => Antimagic;
        // C: youprop.h Acid_resistance
        Acid_resistance acid_resistance => AcidRes;
        // C: youprop.h Stone_resistance
        Stone_resistance stone_resistance => StoneRes;
        // C: youprop.h Halluc_resistance
        Halluc_resistance halluc_resistance => HallucRes;
        // C: youprop.h Deaf (u.uroleplay.deaf is not modelled)
        Deaf deaf => Deaf;
        // C: youprop.h Fumbling
        Fumbling fumbling => Fumbling;
        // C: youprop.h Sleepy
        Sleepy sleepy => Sleepy;
        // C: youprop.h Hunger
        Hunger hunger => Hunger;
        // C: youprop.h See_invisible
        See_invisible see_invisible => SeeInvis;
        // C: youprop.h Blind_telepat
        Blind_telepat blind_telepat => Telepat;
        // C: youprop.h Warning
        Warning warning => Warning;
        // C: youprop.h Searching
        Searching searching => Searching;
        // C: youprop.h Infravision
        Infravision infravision => Infravision;
        // C: youprop.h Displaced
        Displaced displaced => Displaced;
        // C: youprop.h Aggravate_monster
        Aggravate_monster aggravate_monster => AggravateMonster;
        // C: youprop.h Conflict
        Conflict conflict => Conflict;
        // C: youprop.h Jumping
        Jumping jumping => Jumping;
        // C: youprop.h Teleportation
        Teleportation teleportation => Teleport;
        // C: youprop.h Teleport_control
        Teleport_control teleport_control => TeleportControl;
        // C: youprop.h Wwalking (the Plane of Water is not modelled)
        Wwalking wwalking => Wwalking;
        // C: youprop.h Passes_walls
        Passes_walls passes_walls => PassesWalls;
        // C: youprop.h Slow_digestion
        Slow_digestion slow_digestion => SlowDigestion;
        // C: youprop.h Half_spell_damage
        Half_spell_damage half_spell_damage => HalfSpdam;
        // C: youprop.h Regeneration
        Regeneration regeneration => Regeneration;
        // C: youprop.h Energy_regeneration
        Energy_regeneration energy_regeneration => EnergyRegeneration;
        // C: youprop.h Protection
        Protection protection => Protection;
        // C: youprop.h Protection_from_shape_changers
        Protection_from_shape_changers protection_from_shape_changers => ProtFromShapeChangers;
        // C: youprop.h Polymorph
        Polymorph polymorph => Polymorph;
        // C: youprop.h Polymorph_control
        Polymorph_control polymorph_control => PolymorphControl;
        // C: youprop.h Unchanging
        Unchanging unchanging => Unchanging;
        // C: youprop.h Fast
        Fast fast => Fast;
        // C: youprop.h Reflecting
        Reflecting reflecting => Reflecting;
    }

    /// C `Fire_resistance`. Until S2's `setworn` keeps `EFire_resistance`,
    /// a worn suit whose `oc_oprop` is fire resistance counts as it.
    // C: youprop.h Fire_resistance
    pub fn fire_resistance(&self) -> bool {
        self.h_or_e(Prop::FireRes) || self.worn_suit_oprop() == Some(Prop::FireRes)
    }

    /// The `oc_oprop` of the worn suit (the old effective view's source).
    fn worn_suit_oprop(&self) -> Option<Prop> {
        let id = self.equipment.worn(ArmorSlot::Suit)?;
        let item = self.arena.items.get(id)?;
        let carried = item.location == ItemLocation::CarriedBy(self.player_id);
        if !carried || item.class != ItemClass::Armor {
            return None;
        }
        let def = self.ruleset.item(&item.name)?;
        let suit = def
            .armor
            .as_ref()
            .is_some_and(|a| a.slot == ArmorSlot::Suit);
        suit.then_some(def.oprop).flatten()
    }

    /// C `Blind`: `(HBlinded || EBlinded) && !BBlinded`. The `TIMEOUT` part
    /// of `HBlinded` is the affliction timer `blinded` until it moves here;
    /// a form without eyes (`set_uasmon`) is not modelled (M7).
    // C: youprop.h Blind
    pub fn blind(&self) -> bool {
        let w = self.uprop(Prop::Blinded);
        let timed = self.hero.afflictions.transient.blinded > 0;
        (w.intrinsic != 0 || timed || w.extrinsic != 0) && w.blocked == 0
    }

    /// C `Blindfolded`: a worn blindfold or towel.
    // C: youprop.h Blindfolded
    pub fn blindfolded(&self) -> bool {
        self.uprop(Prop::Blinded).extrinsic != 0
    }

    /// C `Hallucination`: the affliction timer `hallucinating` (C's
    /// `HHallucination`) and no `Halluc_resistance`.
    // C: youprop.h Hallucination
    pub fn hallucination(&self) -> bool {
        self.hero.afflictions.transient.hallucinating > 0 && !self.halluc_resistance()
    }

    /// C `Strangled`.
    // C: youprop.h Strangled
    pub fn strangled(&self) -> bool {
        self.uprop(Prop::Strangled).intrinsic != 0
    }

    /// C `Unblind_telepat`: telepathy from a worn item works unblind.
    // C: youprop.h Unblind_telepat
    pub fn unblind_telepat(&self) -> bool {
        self.uprop(Prop::Telepat).extrinsic != 0
    }

    /// C `Clairvoyant`.
    // C: youprop.h Clairvoyant
    pub fn clairvoyant(&self) -> bool {
        self.unblocked(Prop::Clairvoyant)
    }

    /// C `Adornment`: the worn rings of adornment.
    // C: youprop.h Adornment
    pub fn adornment(&self) -> bool {
        self.uprop(Prop::Adorned).extrinsic != 0
    }

    /// C `Invis`.
    // C: youprop.h Invis
    pub fn invis(&self) -> bool {
        self.unblocked(Prop::Invis)
    }

    /// C `Invisible`: invisible and unable to see it.
    // C: youprop.h Invisible
    pub fn invisible(&self) -> bool {
        self.invis() && !self.see_invisible()
    }

    /// C `Stealth` (a steed's `BStealth` is not modelled).
    // C: youprop.h Stealth
    pub fn stealth(&self) -> bool {
        self.unblocked(Prop::Stealth)
    }

    /// C `Levitation`.
    // C: youprop.h Levitation
    pub fn levitation(&self) -> bool {
        self.unblocked(Prop::Levitation)
    }

    /// C `Lev_at_will`: levitation the hero may end with `>` (a blessed
    /// potion's `I_SPECIAL`, or an artifact's `W_ARTI`) and nothing else.
    // C: youprop.h Lev_at_will
    pub fn lev_at_will(&self) -> bool {
        let w = self.uprop(Prop::Levitation);
        let arti = WornMask::W_ARTI.bits();
        (w.intrinsic & I_SPECIAL != 0 || w.extrinsic & arti != 0)
            && w.intrinsic & !(I_SPECIAL | TIMEOUT) == 0
            && w.extrinsic & !arti == 0
    }

    /// C `Flying` (a flying steed is not modelled).
    // C: youprop.h Flying
    pub fn flying(&self) -> bool {
        self.unblocked(Prop::Flying)
    }

    /// C `Very_fast`: speed from anything but an intrinsic source.
    // C: youprop.h Very_fast
    pub fn very_fast(&self) -> bool {
        let w = self.uprop(Prop::Fast);
        w.intrinsic & !INTRINSIC != 0 || w.extrinsic != 0
    }

    /// C `Free_action`.
    // C: youprop.h Free_action
    pub fn free_action(&self) -> bool {
        self.uprop(Prop::FreeAction).extrinsic != 0
    }

    /// C `Fixed_abil`.
    // C: youprop.h Fixed_abil
    pub fn fixed_abil(&self) -> bool {
        self.uprop(Prop::FixedAbil).extrinsic != 0
    }

    /// C `Lifesaved`. Until S2's `setworn` keeps the `W_AMUL` bit, a worn
    /// amulet of life saving counts as it.
    // C: youprop.h Lifesaved
    pub fn lifesaved(&self) -> bool {
        self.uprop(Prop::Lifesaved).extrinsic != 0
            || crate::actions::equipment::worn_amulet_confers_lifesaving(
                &self.equipment,
                &self.arena.items,
                &self.ruleset,
                self.player_id,
            )
    }

    /// C `Half_physical_damage`. `EHalf_physical_damage`'s `W_ART` bit is
    /// read from the carried artifacts (C `set_artifact_intrinsic`) until
    /// artifacts keep it (M7).
    // C: youprop.h Half_physical_damage
    pub fn half_physical_damage(&self) -> bool {
        let carried = self.arena.items_carried_by(self.player_id);
        self.h_or_e(Prop::HalfPhdam)
            || crate::actions::equipment::invent_confers_half_physical_damage(
                carried
                    .into_iter()
                    .filter_map(|id| self.arena.items.get(id)),
            )
    }

    /// Whether the hero resists a monster's melee damage type `ad`: the
    /// fire and cold checks of C `hitmu` (mhitu.c AD_FIRE, AD_COLD).
    pub(crate) fn hero_resists_ad(&self, ad: DamageType) -> bool {
        match ad {
            DamageType::Fire => self.fire_resistance(),
            DamageType::Cold => self.cold_resistance(),
            _ => false,
        }
    }

    /// Whether the hero resists a breath of `breath` (C `zhitu`'s checks).
    // C: zap.c zhitu
    pub(crate) fn hero_resists_breath(&self, breath: BreathType) -> bool {
        match breath {
            BreathType::Fire => self.fire_resistance(),
            BreathType::Cold => self.cold_resistance(),
            BreathType::Shock => self.shock_resistance(),
            BreathType::Poison => self.poison_resistance(),
            BreathType::Disintegration => self.disint_resistance(),
            BreathType::Sleep => self.sleep_resistance(),
        }
    }
}
