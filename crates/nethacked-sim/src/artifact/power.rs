//! What an artifact is made against, defends against and confers (C
//! artifact.c): the predicates over `artilist[]`.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::artifacts::*;
use nethacked_data::mflags::*;
use nethacked_data::{ItemKindId as K, Material, Prop, RaceId, WornMask};
use nethacked_types::{Alignment, DamageType};

use crate::gods::A_ORIGINAL;
use crate::peace::alignment_type;
use crate::world::SimulationWorld;
use nethacked_core::peace::A_NONE;

/// C `mtype` of an artifact: the monsters it is made against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Against {
    /// `SPFX_DFLAG2`: the `M2_*` flags.
    Flags2(u32),
    /// `SPFX_DCLAS`: the class symbol.
    Class(char),
}

/// C `struct artifact` as the game has it: the row with `hack_artifacts`'s
/// changes for the hero's role.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Arti {
    /// Its index in the ruleset's artifacts.
    pub(crate) m: usize,
    pub(crate) spfx: u64,
    pub(crate) cspfx: u64,
    pub(crate) attk: ArtiAttack,
    /// C `defn.adtyp`, `Phys` for `NO_DFNS`.
    pub(crate) defn: DamageType,
    /// C `cary.adtyp`, `Phys` for `NO_CARY`.
    pub(crate) cary: DamageType,
    pub(crate) mtype: Option<Against>,
    pub(crate) alignment: Alignment,
}

/// C `mtype`'s constant of the name `word`.
// C: artilist.h artilist
fn against(word: &str) -> Option<Against> {
    Some(match word {
        "M2_ELF" => Against::Flags2(M2_ELF),
        "M2_ORC" => Against::Flags2(M2_ORC),
        "M2_DEMON" => Against::Flags2(M2_DEMON),
        "M2_WERE" => Against::Flags2(M2_WERE),
        "M2_GIANT" => Against::Flags2(M2_GIANT),
        "M2_UNDEAD" => Against::Flags2(M2_UNDEAD),
        "S_DRAGON" => Against::Class('D'),
        "S_OGRE" => Against::Class('O'),
        "S_TROLL" => Against::Class('T'),
        _ => return None,
    })
}

/// `defends`'s dragon part: whether scales or scale mail of kind `armor`
/// protect against `adtyp`. The silver ones protect against no attack.
// C: part of `defends` (artifact.c)
pub(crate) fn dragon_armor_defends(adtyp: DamageType, armor: K) -> bool {
    let scales = if (K::GRAY_DRAGON_SCALE_MAIL..=K::YELLOW_DRAGON_SCALE_MAIL).contains(&armor) {
        // convert mail to scales
        K(armor.0 + K::GRAY_DRAGON_SCALES.0 - K::GRAY_DRAGON_SCALE_MAIL.0)
    } else {
        armor
    };
    scales
        == match adtyp {
            DamageType::MagicMissile => K::GRAY_DRAGON_SCALES,
            DamageType::Hallucinate => K::GOLD_DRAGON_SCALES,
            DamageType::Fire => K::RED_DRAGON_SCALES,
            DamageType::Cold => K::WHITE_DRAGON_SCALES,
            DamageType::DrainStr | DamageType::Disease => K::GREEN_DRAGON_SCALES,
            DamageType::Sleep | DamageType::Paralyze => K::ORANGE_DRAGON_SCALES,
            DamageType::Disintegrate | DamageType::DrainLife => K::BLACK_DRAGON_SCALES,
            DamageType::Elec | DamageType::Slow => K::BLUE_DRAGON_SCALES,
            DamageType::Acid | DamageType::Stone => K::YELLOW_DRAGON_SCALES,
            _ => return false,
        }
}

impl SimulationWorld {
    /// C `get_artifact(obj)`'s row, `None` for `ART_NONARTIFACT`.
    // C: artifact.c get_artifact
    pub(crate) fn arti(&self, obj: ItemId) -> Option<Arti> {
        self.arti_at(self.get_artifact(obj)?)
    }

    /// C `artilist[m]`, `m` the index in the ruleset's artifacts.
    pub(crate) fn arti_at(&self, m: usize) -> Option<Arti> {
        let def = self.ruleset.artifacts.get(m)?;
        let (spfx, ..) = artifact_marks(&def.id)?;
        let p = &def.powers;
        let none = ArtiAttack {
            ad: DamageType::Phys,
            n: 0,
            d: 0,
        };
        let ad = |a: Option<ArtiAttack>| a.map_or(DamageType::Phys, |a| a.ad);
        Some(Arti {
            m,
            spfx,
            cspfx: p.cspfx,
            attk: p.attack.unwrap_or(none),
            defn: ad(p.defense),
            cary: ad(p.carried),
            mtype: p.targets.as_deref().and_then(against),
            alignment: self.arti_alignment(def),
        })
    }

    /// The artifact's alignment: that of the hero's own role's gift and of her
    /// quest's artifact is the one she began with. Its role: Excalibur can be
    /// used by any lawful character, not just knights ([`Self::arti_role`]).
    // C: artifact.c hack_artifacts
    pub(crate) fn arti_alignment(&self, def: &ArtifactDef) -> Alignment {
        let align = artifact_marks(&def.id).map_or(Alignment::Unaligned, |(_, a, _)| a);
        match self.arti_role_is_hers(def) && align != Alignment::Unaligned {
            true => self.gods.ualignbase[A_ORIGINAL],
            false => align,
        }
    }

    /// C `Role_if(art->role)`.
    fn arti_role_is_hers(&self, def: &ArtifactDef) -> bool {
        let role = def.role.as_deref();
        role.is_some_and(|r| artifact_role_matches(r, self.role_name()))
    }

    /// The role it is made for, `None` for `NON_PM`.
    // C: artifact.c hack_artifacts
    pub(crate) fn arti_role<'a>(&self, def: &'a ArtifactDef) -> Option<&'a str> {
        let excalibur = def.id == "ART_EXCALIBUR" && !self.arti_role_is_hers(def);
        def.role.as_deref().filter(|_| !excalibur)
    }

    /// C `init_artifacts()`: no artifact is in the game and none discovered.
    /// `hack_artifacts` is [`Self::arti_alignment`] and [`Self::arti_role`],
    /// which read the hero's role.
    // C: artifact.c init_artifacts
    pub(crate) fn init_artifacts(&mut self) {
        self.arena.artiexist.clear();
    }

    /// C `arti_reflects(obj)`: whether a monster reflects by the artifact.
    // C: artifact.c arti_reflects
    pub(crate) fn arti_reflects(&self, obj: ItemId) -> bool {
        let mask = self.arena.items[obj].obj.owornmask | self.worn.owornmask(obj).bits();
        let worn = mask & !WornMask::W_ART.bits() != 0;
        self.arti(obj)
            .is_some_and(|a| (worn && a.spfx & SPFX_REFLECT != 0) || a.cspfx & SPFX_REFLECT != 0)
    }

    /// C `shade_glare(obj)`: silver and what is made against the undead
    /// harm a shade.
    // C: artifact.c shade_glare
    pub(crate) fn shade_glare(&self, obj: ItemId) -> bool {
        self.material(obj) == Material::Silver
            || self.arti(obj).is_some_and(|a| {
                a.spfx & SPFX_DFLAG2 != 0 && a.mtype == Some(Against::Flags2(M2_UNDEAD))
            })
    }

    /// C `attacks(adtyp, otmp)`.
    // C: artifact.c attacks
    pub(crate) fn attacks(&self, adtyp: DamageType, otmp: ItemId) -> bool {
        self.arti(otmp).is_some_and(|a| a.attk.ad == adtyp)
    }

    /// C `defends(adtyp, otmp)`: an artifact worn or wielded, or dragon armor.
    // C: artifact.c defends
    pub(crate) fn defends(&self, adtyp: DamageType, otmp: ItemId) -> bool {
        if let Some(a) = self.arti(otmp) {
            return a.defn == adtyp;
        }
        self.otyp(otmp)
            .filter(|k| (K::GRAY_DRAGON_SCALE_MAIL..=K::YELLOW_DRAGON_SCALES).contains(k))
            .is_some_and(|k| dragon_armor_defends(adtyp, k))
    }

    /// C `defends_when_carried(adtyp, otmp)`.
    // C: artifact.c defends_when_carried
    pub(crate) fn defends_when_carried(&self, adtyp: DamageType, otmp: ItemId) -> bool {
        self.arti(otmp).is_some_and(|a| a.cary == adtyp)
    }

    /// C `protects(otmp, being_worn)`: whether it confers Protection.
    // C: artifact.c protects
    pub(crate) fn protects(&self, otmp: ItemId, being_worn: bool) -> bool {
        if being_worn && self.oc_oprop(otmp) == Some(Prop::Protection) {
            return true;
        }
        self.arti(otmp).is_some_and(|a| {
            a.cspfx & SPFX_PROTECT != 0 || (being_worn && a.spfx & SPFX_PROTECT != 0)
        })
    }

    /// C `bane_applies(oart, mon)`: whether the artifact is made against `mon`.
    // C: artifact.c bane_applies
    pub(super) fn bane_applies(&self, oart: &Arti, mon: ActorId) -> bool {
        // C clears the other spfx fields for spec_applies
        oart.spfx & SPFX_DBONUS != 0 && self.made_against(oart, mon)
    }

    /// C `spec_applies(weap, mtmp)`: whether the artifact's special attacks
    /// apply against `mtmp`. (No row has `SPFX_DMONS` or `SPFX_DFLAG1`.)
    // C: artifact.c spec_applies
    pub(super) fn spec_applies(&mut self, weap: &Arti, mtmp: ActorId) -> bool {
        if weap.spfx & (SPFX_DBONUS | SPFX_ATTK) == 0 {
            return weap.attk.ad == DamageType::Phys;
        }
        if weap.spfx & SPFX_DBONUS != 0 {
            return self.made_against(weap, mtmp);
        }
        self.mdat(mtmp).is_some() && self.brand_applies(weap.attk.ad, mtmp)
    }

    /// The `SPFX_DBONUS` branches of `spec_applies`.
    // C: artifact.c spec_applies
    fn made_against(&self, weap: &Arti, mtmp: ActorId) -> bool {
        let yours = mtmp == self.player_id;
        let Some(ptr) = self.mdat(mtmp) else {
            return false;
        };
        let (flags2, mlet, maligntyp) = (ptr.flags2, ptr.glyph, i32::from(ptr.maligntyp));
        if weap.spfx & SPFX_DCLAS != 0 {
            weap.mtype == Some(Against::Class(mlet))
        } else if weap.spfx & SPFX_DFLAG2 != 0 {
            let Some(Against::Flags2(mtype)) = weap.mtype else {
                return false;
            };
            let hers = yours
                && ((!self.hero.upolyd() && self.race_selfmask() & mtype != 0)
                    || (mtype & M2_WERE != 0 && self.plight.ulycn.is_some()));
            flags2 & mtype != 0 || hers
        } else {
            let align = alignment_type(weap.alignment);
            match yours {
                true => self.hero_alignment() != weap.alignment,
                false => maligntyp == i32::from(A_NONE) || maligntyp.signum() != align,
            }
        }
    }

    /// The `SPFX_ATTK` branch of `spec_applies`: the target does not resist
    /// the artifact's element.
    // C: artifact.c spec_applies
    fn brand_applies(&mut self, adtyp: DamageType, mtmp: ActorId) -> bool {
        if self.defended(mtmp, adtyp) {
            return false;
        }
        let yours = mtmp == self.player_id;
        let elem = |w: &Self, p: Prop| match yours {
            true => w.h_or_e(p),
            false => w.resists_elem(mtmp, p),
        };
        !match adtyp {
            DamageType::Fire => elem(self, Prop::FireRes),
            DamageType::Cold => elem(self, Prop::ColdRes),
            DamageType::Elec => elem(self, Prop::ShockRes),
            DamageType::MagicMissile | DamageType::Stun if yours => self.antimagic(),
            DamageType::MagicMissile | DamageType::Stun => {
                let mr = self.mdat(mtmp).map_or(0, |d| i64::from(d.mr));
                i64::from(self.rn2(100)) < mr
            }
            DamageType::DrainStr => elem(self, Prop::PoisonRes),
            DamageType::DrainLife if yours => self.h_or_e(Prop::DrainRes),
            DamageType::DrainLife => self.resists_drli(mtmp),
            DamageType::Stone => elem(self, Prop::StoneRes),
            _ => true, // impossible("Weird weapon special attack.")
        }
    }

    /// C `gu.urace.selfmask`.
    // C: role.c races
    fn race_selfmask(&self) -> u32 {
        match self.hero_race {
            RaceId::Human => M2_HUMAN,
            RaceId::Elf => M2_ELF,
            RaceId::Dwarf => M2_DWARF,
            RaceId::Gnome => M2_GNOME,
            RaceId::Orc => M2_ORC,
        }
    }

    /// C `spec_m2(otmp)`: the `M2_*` flags of the monsters it is made against.
    // C: artifact.c spec_m2
    pub(crate) fn spec_m2(&self, otmp: ItemId) -> u32 {
        match self.arti(otmp).and_then(|a| a.mtype) {
            Some(Against::Flags2(m2)) => m2,
            _ => 0,
        }
    }

    /// C `spec_abon(otmp, mon)`: the special attack bonus.
    // C: artifact.c spec_abon
    pub(crate) fn spec_abon(&mut self, otmp: ItemId, mon: ActorId) -> i32 {
        match self.arti(otmp) {
            Some(weap) if weap.attk.n != 0 && self.spec_applies(&weap, mon) => {
                self.rnd(u32::from(weap.attk.n)) as i32
            }
            _ => 0,
        }
    }

    /// C `spec_dbon(otmp, mon, tmp)`: the special damage bonus, and C
    /// `gs.spec_dbon_applies`.
    // C: artifact.c spec_dbon
    pub(crate) fn spec_dbon(&mut self, otmp: ItemId, mon: ActorId, tmp: i32) -> (i32, bool) {
        let Some(weap) = self.arti(otmp) else {
            return (0, false);
        };
        let attk = weap.attk;
        let applies = if attk.ad == DamageType::Phys && attk.n == 0 && attk.d == 0 {
            false // `NO_ATTK`
        } else {
            // Grimtooth has SPFX settings to warn against elves but we want
            // its damage bonus to apply to all targets
            self.is_art(Some(otmp), "ART_GRIMTOOTH") || self.spec_applies(&weap, mon)
        };
        let dbon = match (applies, attk.d) {
            (false, _) => 0,
            (true, 0) => tmp.max(1),
            (true, d) => self.rnd(u32::from(d)) as i32,
        };
        (dbon, applies)
    }

    /// C `undiscovered_artifact(m)`: it has not been fully identified.
    // C: artifact.c undiscovered_artifact
    pub(crate) fn undiscovered_artifact(&self, id: &str) -> bool {
        !self.arena.artiexist.discovered().iter().any(|a| a == id)
    }

    /// C `resists_blnd_by_arti(mon)`: an artifact wielded or carried keeps the
    /// light from blinding it.
    // C: mondata.c resists_blnd_by_arti
    pub(crate) fn resists_blnd_by_arti(&self, mon: ActorId) -> bool {
        self.wielded_by(mon)
            .is_some_and(|o| self.oartifact(o).is_some() && self.defends(DamageType::Blind, o))
            || (self.minvent(mon).into_iter())
                .any(|o| self.defends_when_carried(DamageType::Blind, o))
    }

    /// C `is_you ? uwep : MON_WEP(mon)`.
    pub(crate) fn wielded_by(&self, mon: ActorId) -> Option<ItemId> {
        match mon == self.player_id {
            true => self.uwep(),
            false => self.arena.actors[mon].mon.mw,
        }
    }
}
