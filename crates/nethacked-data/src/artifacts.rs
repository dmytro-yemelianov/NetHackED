//! C existing-object artifact generation; divine gifts and hack_artifacts excluded.
use crate::{ItemKindId, Ruleset};
use nethacked_arena::ItemRecord;
use nethacked_types::ArtiExist;
use nethacked_types::{Alignment, DamageType};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ArtifactDef {
    pub id: String,
    pub item: ItemKindId,
    pub base: ItemKindId,
    pub nogen: bool,
    pub gen_spe: i16,
    pub gift_value: u8,
    pub role: Option<String>,
    /// C `artilist[]`'s attacks, powers, target, price and colour.
    #[serde(default, skip_serializing_if = "ArtifactPowers::is_default")]
    pub powers: ArtifactPowers,
    /// C artifact.c:2838 permapoisoned (canonical Grimtooth predicate).
    pub permanent_poison: bool,
}
/// C `struct attack` of an artifact: its damage type and dice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ArtiAttack {
    pub ad: DamageType,
    pub n: u8,
    pub d: u8,
}

/// The rest of C `struct artifact`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ArtifactPowers {
    pub attack: Option<ArtiAttack>,
    pub defense: Option<ArtiAttack>,
    pub carried: Option<ArtiAttack>,
    /// C `cspfx`: the powers it has while carried.
    pub cspfx: u64,
    /// C `mtype`: the flag or class of the monsters it is made against.
    pub targets: Option<String>,
    /// C `inv_prop`: what invoking it does.
    pub invoke: Option<String>,
    pub cost: u32,
    pub color: Option<String>,
}
impl ArtifactPowers {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
type ArtifactRow = (
    &'static str,
    ItemKindId,
    ItemKindId,
    bool,
    i16,
    u8,
    Option<&'static str>,
    bool,
);
include!("generated/artifacts.rs");
pub fn canonical_artifact_id(item: ItemKindId) -> Option<&'static str> {
    ARTIFACT_ROWS.iter().find(|a| a.1 == item).map(|a| a.0)
}
/// C `SPFX_RESTR`: it cannot be named.
// C: artifact.h
pub const SPFX_RESTR: u64 = 0x0000_0002;
/// C `SPFX_INTEL`: it has a mind of its own.
// C: artifact.h
pub const SPFX_INTEL: u64 = 0x0000_0004;
/// C `SPFX_SPEAK`: it speaks when wielded.
// C: artifact.h
pub const SPFX_SPEAK: u64 = 0x0000_0008;
/// C `SPFX_WARN`: it warns of danger.
// C: artifact.h
pub const SPFX_WARN: u64 = 0x0000_0020;
/// C `SPFX_ATTK`: it has a special attack, `attk`.
// C: artifact.h
pub const SPFX_ATTK: u64 = 0x0000_0040;
/// C `SPFX_DRLI`: it drains levels.
// C: artifact.h
pub const SPFX_DRLI: u64 = 0x0000_0100;
/// C `SPFX_SEARCH`: it helps to search.
// C: artifact.h
pub const SPFX_SEARCH: u64 = 0x0000_0200;
/// C `SPFX_BEHEAD`: it beheads.
// C: artifact.h
pub const SPFX_BEHEAD: u64 = 0x0000_0400;
/// C `SPFX_HALRES`: it blocks hallucinations.
// C: artifact.h
pub const SPFX_HALRES: u64 = 0x0000_0800;
/// C `SPFX_ESP`: extrasensory perception.
// C: artifact.h
pub const SPFX_ESP: u64 = 0x0000_1000;
/// C `SPFX_STLTH`: stealth.
// C: artifact.h
pub const SPFX_STLTH: u64 = 0x0000_2000;
/// C `SPFX_REGEN`: regeneration.
// C: artifact.h
pub const SPFX_REGEN: u64 = 0x0000_4000;
/// C `SPFX_EREGEN`: energy regeneration.
// C: artifact.h
pub const SPFX_EREGEN: u64 = 0x0000_8000;
/// C `SPFX_HSPDAM`: half spell damage.
// C: artifact.h
pub const SPFX_HSPDAM: u64 = 0x0001_0000;
/// C `SPFX_HPHDAM`: half physical damage.
// C: artifact.h
pub const SPFX_HPHDAM: u64 = 0x0002_0000;
/// C `SPFX_TCTRL`: teleport control.
// C: artifact.h
pub const SPFX_TCTRL: u64 = 0x0004_0000;
/// C `SPFX_LUCK`: it counts as a luck stone.
// C: artifact.h
pub const SPFX_LUCK: u64 = 0x0008_0000;
/// C `SPFX_DCLAS`: attack bonus on a class of monsters.
// C: artifact.h
pub const SPFX_DCLAS: u64 = 0x0020_0000;
/// C `SPFX_DFLAG2`: attack bonus on the monsters of an `M2_*` flag.
// C: artifact.h
pub const SPFX_DFLAG2: u64 = 0x0080_0000;
/// C `SPFX_DALIGN`: attack bonus on those not of its alignment.
// C: artifact.h
pub const SPFX_DALIGN: u64 = 0x0100_0000;
/// C `SPFX_DBONUS`: attack bonus on what `mtype` tells.
// C: artifact.h
pub const SPFX_DBONUS: u64 = 0x01f0_0000;
/// C `SPFX_XRAY`: X-ray vision.
// C: artifact.h
pub const SPFX_XRAY: u64 = 0x0200_0000;
/// C `SPFX_REFLECT`: reflection.
// C: artifact.h
pub const SPFX_REFLECT: u64 = 0x0400_0000;
/// C `SPFX_PROTECT`: protection.
// C: artifact.h
pub const SPFX_PROTECT: u64 = 0x0800_0000;
/// C `artilist[]`'s `spfx`, `alignment` and `race` (the name of the race's
/// monster) of the artifact `id`.
pub fn artifact_marks(id: &str) -> Option<(u64, Alignment, Option<&'static str>)> {
    let row = ARTIFACT_MARKS.iter().find(|a| a.0 == id);
    row.map(|a| (a.1, a.2, a.3))
}
pub fn vanilla_artifacts() -> Vec<ArtifactDef> {
    ARTIFACT_ROWS
        .iter()
        .map(|a| ArtifactDef {
            id: a.0.to_owned(),
            item: a.1,
            base: a.2,
            nogen: a.3,
            gen_spe: a.4,
            gift_value: a.5,
            role: a.6.map(str::to_owned),
            permanent_poison: a.7,
            powers: artifact_powers(a.0),
        })
        .collect()
}
impl Ruleset {
    /// Resolve only an owned definition's canonical ID, including old packs
    /// lacking random-generation metadata. No display-name guessing.
    pub fn artifact_id_for_item(&self, name: &str) -> Option<&'static str> {
        self.item(name)
            .and_then(|d| d.id)
            .and_then(canonical_artifact_id)
    }

    /// C: part of mk_artifact (artifact.c:172), for (obj, A_NONE, 99, TRUE), in extracted C order.
    pub fn make_existing_artifact(
        &self,
        item: &mut ItemRecord,
        base: ItemKindId,
        role: &str,
        history: &mut ArtiExist,
        mut rn2: impl FnMut(u32) -> u32,
    ) {
        if self.item_by_id(base).is_none_or(|d| d.unique) {
            return;
        }
        let candidates: Vec<_> = self
            .artifacts
            .iter()
            .filter(|a| {
                a.base == base
                    && !a.nogen
                    && !history.contains(&a.id)
                    && (a.gift_value <= 99
                        || a.role
                            .as_deref()
                            .is_some_and(|r| artifact_role_matches(r, role)))
                    && self.item_by_id(a.item).is_some()
            })
            .collect();
        if candidates.is_empty() {
            return;
        }
        let n = candidates.len() as u32;
        let a = candidates[rn2(n).min(n - 1) as usize];
        self.christen_artifact(item, a, history);
    }

    /// The end of C `mk_artifact` once the artifact is chosen: `oname` and the
    /// artifact's history, no erosion, and `gen_spe` added to the charge.
    // C: part of `oname` (do_name.c)
    pub fn christen_artifact(
        &self,
        item: &mut ItemRecord,
        a: &ArtifactDef,
        history: &mut ArtiExist,
    ) {
        if let Some(def) = self.item_by_id(a.item) {
            item.name = def.name.clone();
        }
        item.artifact_id = Some(a.id.clone());
        history.insert(a.id.clone());
        // C: artifact.c artifact_exists (the turn its power is ready again)
        item.obj.age = 0;
        item.erosion = 0;
        let spe = i32::from(item.enchantment) + i32::from(a.gen_spe);
        if (-10..10).contains(&spe) {
            item.enchantment = spe as i8;
        }
        if a.permanent_poison {
            item.poisoned = true;
        }
    }
}

/// C role monster symbols differ from represented hero role identifiers.
pub fn artifact_role_matches(c_role: &str, hero_role: &str) -> bool {
    let role = match c_role {
        // C's own name of the role is "Archeologist", as in a replay
        "ARCHEOLOGIST" if !hero_role.eq_ignore_ascii_case(c_role) => "Archaeologist",
        "CAVE_DWELLER" => "Caveman",
        "CLERIC" => "Priest",
        other => other,
    };
    role.eq_ignore_ascii_case(hero_role)
}
