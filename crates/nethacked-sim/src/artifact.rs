//! Artifacts made and named (C artifact.c, do_name.c `oname`).

use std::sync::Arc;

use nethacked_arena::ItemId;
use nethacked_data::artifacts::{artifact_marks, artifact_role_matches, ArtifactDef};
use nethacked_data::{item_skill_id, race_hostile, WornMask};
use nethacked_types::{Alignment, ItemClass, SkillLevel};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// C `ONAME_WISH`: made by a wish.
// C: hack.h
pub(crate) const ONAME_WISH: u32 = 0x0004;
/// C `ONAME_RANDOM`: made at random, the default origin.
// C: hack.h
pub(crate) const ONAME_RANDOM: u32 = 0x0080;
/// C `ONAME_KNOW_ARTI`: she knows that it is in the game.
// C: hack.h
pub(crate) const ONAME_KNOW_ARTI: u32 = 0x0100;

impl SimulationWorld {
    /// C `exist_artifact(otyp, artiname(art))`: the artifact is in the game.
    // C: artifact.c exist_artifact
    pub(crate) fn exist_artifact(&mut self, art: &str) -> bool {
        self.register_existing_artifacts();
        self.arena.artifact_history.contains(art)
    }

    /// C `oname(obj, artiname(art), ...)`: the object becomes the artifact,
    /// unless it is one or the artifact is in the game already.
    // C: do_name.c oname
    pub(crate) fn oname_artifact(&mut self, obj: ItemId, art: &str, events: &mut Vec<GameEvent>) {
        if self.arena.items[obj].artifact_id.is_some() || self.exist_artifact(art) {
            return;
        }
        let rules = Arc::clone(&self.ruleset);
        let Some(a) = rules.artifacts.iter().find(|a| a.id == art) else {
            return;
        };
        let history = &mut self.arena.artifact_history;
        rules.christen_artifact(&mut self.arena.items[obj], a, history);
        // can't dual-wield with artifact as secondary weapon
        if self.uswapwep() == Some(obj) {
            self.untwoweapon(events);
        }
        // activate warning if you've just named your weapon "Sting"
        if self.uwep() == Some(obj) {
            let mut worn = self.worn_parts();
            worn.set_artifact_intrinsic(obj, true, WornMask::W_WEP);
        }
        // if obj is owned by a shop, increase your bill
        if self.arena.items[obj].obj.unpaid {
            self.alter_cost(obj, 0);
        }
    }

    /// C `mk_artifact(NULL, alignment, max_giftvalue, adjust_spe)`: a new artifact for her of
    /// that god, or `None` when there is none left. The first choice of her role goes before all
    /// others. (C's `dispose_of_orig_obj` is for an object given with an alignment, which no
    /// caller does.)
    // C: artifact.c mk_artifact
    pub(crate) fn mk_artifact_aligned(
        &mut self,
        alignment: Alignment,
        max_giftvalue: u8,
        adjust_spe: bool,
    ) -> Option<ItemId> {
        let rules = Arc::clone(&self.ruleset);
        let eligible = self.eligible_gifts(&rules.artifacts, alignment, max_giftvalue);
        if eligible.is_empty() {
            return None;
        }
        let m = eligible[self.rn2(eligible.len() as u32) as usize];
        let art = &rules.artifacts[m];
        let id = self.mksobj(art.base, true, false);
        let spe = self.arena.items[id].enchantment;
        let (item, history) = (&mut self.arena.items[id], &mut self.arena.artifact_history);
        rules.christen_artifact(item, art, history); // no erosion, oname, gen_spe
        item.obj.oeroded2 = 0;
        if !adjust_spe {
            item.enchantment = spe;
        }
        self.set_own_weight(id);
        Some(id)
    }

    /// `mk_artifact`'s candidates of an alignment, or its fallback list.
    // C: part of `mk_artifact` (artifact.c)
    fn eligible_gifts(
        &mut self,
        artilist: &[ArtifactDef],
        alignment: Alignment,
        max_giftvalue: u8,
    ) -> Vec<usize> {
        self.register_existing_artifacts();
        let role = self.role_name.clone();
        let (mut eligible, mut fallback) = (Vec::new(), Vec::new());
        for (m, a) in artilist.iter().enumerate() {
            let role_if = (a.role.as_deref()).is_some_and(|r| artifact_role_matches(r, &role));
            if self.arena.artifact_history.contains(&a.id)
                || a.nogen
                || (a.gift_value > max_giftvalue && !role_if)
            {
                continue;
            }
            let Some((_, align, race)) = artifact_marks(&a.id) else {
                continue;
            };
            // avoid enemies' equipment
            let hostile = race.and_then(|r| self.ruleset.monster(r)?.m2_race);
            if (align != alignment && align != Alignment::Unaligned)
                || race_hostile(self.hero_race, hostile)
            {
                continue;
            }
            if role_if {
                return vec![m]; // the only possibility
            }
            if self.gift_suits(a, align) {
                eligible.push(m);
            } else if eligible.is_empty() {
                fallback.push(m);
            }
        }
        match eligible.is_empty() {
            true => fallback,
            false => eligible,
        }
    }

    /// Whether the artifact is one to pick from: unaligned ones are less likely before the first
    /// gift, and so is a weapon she cannot become skilled in.
    // C: part of `mk_artifact` (artifact.c)
    fn gift_suits(&mut self, a: &ArtifactDef, align: Alignment) -> bool {
        let class = self.ruleset.item_by_id(a.base).map(|d| d.class);
        let skill = match class {
            Some(ItemClass::Weapon) => item_skill_id(a.base)
                .map_or(SkillLevel::Restricted, |(s, _)| {
                    self.hero.skills.max_level(s)
                }),
            _ => SkillLevel::Skilled,
        };
        (align != Alignment::Unaligned || self.gods.ugifts > 0 || self.rn2(3) == 0)
            && (self.rn2(4) == 0
                || skill >= SkillLevel::Skilled
                || (skill >= SkillLevel::Basic && self.rn2(2) != 0))
    }

    /// C `artifact_origin(arti, aflags)`: the artifact `arti` is in the game.
    // not modelled: the flags of how it came, which only the end of the game tells (M8)
    // C: artifact.c artifact_origin
    #[allow(clippy::ptr_arg)] // the signature of its callers' cards
    pub(crate) fn artifact_origin(
        &mut self,
        arti: ItemId,
        _aflags: u32,
        _events: &mut Vec<GameEvent>,
    ) {
        if let Some(art) = self.arena.items[arti].artifact_id.clone() {
            self.arena.artifact_history.insert(art);
        }
    }

    /// C `discover_artifact(m)`.
    // not modelled: artidisco[], the list of the artifacts she knows, which has no state (M8)
    // C: artifact.c discover_artifact
    #[allow(clippy::ptr_arg)] // the signature of its callers' cards
    pub(crate) fn discover_artifact(&mut self, _m: usize, _events: &mut Vec<GameEvent>) {}

    /// C `permapoisoned(obj)`: Grimtooth is always poisoned.
    // C: artifact.c permapoisoned
    pub(crate) fn permapoisoned(&self, obj: ItemId) -> bool {
        self.is_art(Some(obj), "ART_GRIMTOOTH")
    }
}
