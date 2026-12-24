//! Rule pack resolution: applying additions, removals, and patches onto a base Ruleset.

use nethacked_data::ruleset::{ItemDef, MonsterDef, PackManifest, RoleDef, Ruleset};

use crate::format::{PackDir, RolePatch};
use crate::{Diagnostic, PackError};

/// Resolves a parsed PackDir against a base Ruleset to produce a new Ruleset.
pub fn resolve(pack: &PackDir, base: &Ruleset) -> Result<Ruleset, PackError> {
    let mut monsters = base.monsters.clone();
    let mut items = base.items.clone();
    let mut roles = base.roles.clone();

    // 1. Process monsters
    for patch in &pack.monsters {
        let name_lower = patch.name.to_ascii_lowercase();
        if patch.remove {
            let initial_len = monsters.len();
            monsters.retain(|m| m.name.to_ascii_lowercase() != name_lower);
            if monsters.len() == initial_len {
                return Err(PackError::Resolve(Diagnostic {
                    file: "monsters.toml".into(),
                    entry: patch.name.clone(),
                    field: None,
                    message: "cannot remove non-existent monster".into(),
                }));
            }
        } else if patch.new {
            if monsters
                .iter()
                .any(|m| m.name.to_ascii_lowercase() == name_lower)
            {
                return Err(PackError::Resolve(Diagnostic {
                    file: "monsters.toml".into(),
                    entry: patch.name.clone(),
                    field: None,
                    message: "monster with this name already exists".into(),
                }));
            }

            macro_rules! req_m_field {
                ($field:ident) => {
                    patch.$field.clone().ok_or_else(|| {
                        PackError::Resolve(Diagnostic {
                            file: "monsters.toml".into(),
                            entry: patch.name.clone(),
                            field: Some(stringify!($field).into()),
                            message: "missing required field for new monster".into(),
                        })
                    })?
                };
            }

            let mut def = MonsterDef {
                id: None,
                name: patch.name.clone(),
                glyph: req_m_field!(glyph),
                corpse_timeout_policy: patch.corpse_timeout_policy.unwrap_or_default(),
                corpse_thaw_policy: patch.corpse_thaw_policy.unwrap_or_default(),
                base_hp: req_m_field!(base_hp),
                max_hp: req_m_field!(max_hp),
                sample_hp: patch.sample_hp.unwrap_or(false),
                ac: req_m_field!(ac),
                level: req_m_field!(level),
                speed: req_m_field!(speed),
                alignment: req_m_field!(alignment),
                intrinsics: req_m_field!(intrinsics),
                attacks: req_m_field!(attacks),
                size: req_m_field!(size),
                peaceful_by_default: req_m_field!(peaceful_by_default),
                always_hostile: req_m_field!(always_hostile),
                maligntyp: req_m_field!(maligntyp),
                msound: req_m_field!(msound),
                m2_race: patch.m2_race.unwrap_or(None),
                is_human: req_m_field!(is_human),
                is_unique: req_m_field!(is_unique),
                mindless: req_m_field!(mindless),
                ai_behavior: req_m_field!(ai_behavior),
                abilities: req_m_field!(abilities),
                // Optional: a new species is never generated at random unless given a weight.
                difficulty: patch.difficulty.unwrap_or(0),
                frequency: patch.frequency.unwrap_or(0),
                body_weight: patch.body_weight.unwrap_or(0),
                corpse_nutrition: patch.corpse_nutrition.unwrap_or(0),
                gen_flags: patch.gen_flags.clone().unwrap_or_default(),
                flags: patch.flags.clone().unwrap_or_default(),
                // Optional: a new species has no C resistance and no colour unless the pack says so
                // (`mr`, `resists`, `conveys`, `color`); `reconcile` reads them.
                mr: 0,
                resists: nethacked_data::MResist::default(),
                conveys: nethacked_data::MResist::default(),
                color: nethacked_data::NO_COLOR,
                flags1: Default::default(),
                flags2: Default::default(),
                flags3: Default::default(),
            };
            crate::species::reconcile(&mut def, patch)?;
            monsters.push(def);
        } else {
            // Patch existing
            let target = monsters
                .iter_mut()
                .find(|m| m.name.to_ascii_lowercase() == name_lower)
                .ok_or_else(|| {
                    PackError::Resolve(Diagnostic {
                        file: "monsters.toml".into(),
                        entry: patch.name.clone(),
                        field: None,
                        message: "cannot patch non-existent monster".into(),
                    })
                })?;

            patch_monster(target, patch);
            crate::species::reconcile(target, patch)?;
        }
    }

    // 2. Process items
    for patch in &pack.items {
        if patch.clear_worn_property && patch.oprop.is_some() {
            return Err(PackError::Resolve(Diagnostic {
                file: "items.toml".into(),
                entry: patch.name.clone(),
                field: Some("worn_property".into()),
                message: "cannot set and clear worn_property together".into(),
            }));
        }
        let name_lower = patch.name.to_ascii_lowercase();
        if patch.remove {
            let initial_len = items.len();
            items.retain(|i| i.name.to_ascii_lowercase() != name_lower);
            if items.len() == initial_len {
                return Err(PackError::Resolve(Diagnostic {
                    file: "items.toml".into(),
                    entry: patch.name.clone(),
                    field: None,
                    message: "cannot remove non-existent item".into(),
                }));
            }
        } else if patch.new {
            if items
                .iter()
                .any(|i| i.name.to_ascii_lowercase() == name_lower)
            {
                return Err(PackError::Resolve(Diagnostic {
                    file: "items.toml".into(),
                    entry: patch.name.clone(),
                    field: None,
                    message: "item with this name already exists".into(),
                }));
            }

            macro_rules! req_i_field {
                ($field:ident) => {
                    patch.$field.clone().ok_or_else(|| {
                        PackError::Resolve(Diagnostic {
                            file: "items.toml".into(),
                            entry: patch.name.clone(),
                            field: Some(stringify!($field).into()),
                            message: "missing required field for new item".into(),
                        })
                    })?
                };
            }

            let def = ItemDef {
                unique: patch.unique.unwrap_or_default(),
                id: None,
                name: patch.name.clone(),
                class: req_i_field!(class),
                weight: req_i_field!(weight),
                cost: req_i_field!(cost),
                damage_small: req_i_field!(damage_small),
                damage_large: req_i_field!(damage_large),
                ac_bonus: req_i_field!(ac_bonus),
                is_container: req_i_field!(is_container),
                is_bag_of_holding: req_i_field!(is_bag_of_holding),
                oc_magic: req_i_field!(oc_magic),
                wand_dir: patch.wand_dir.unwrap_or(None),
                nutrition: req_i_field!(nutrition),
                oc_delay: patch.oc_delay.unwrap_or_default(),
                oprop: (!patch.clear_worn_property)
                    .then_some(patch.oprop)
                    .flatten(),
                armor: patch.armor.clone().unwrap_or(None),
                generation_weight: patch.generation_weight.unwrap_or_default(),
                generation_weight_missing: false,
            };
            items.push(def);
        } else {
            // Patch existing
            let target = items
                .iter_mut()
                .find(|i| i.name.to_ascii_lowercase() == name_lower)
                .ok_or_else(|| {
                    PackError::Resolve(Diagnostic {
                        file: "items.toml".into(),
                        entry: patch.name.clone(),
                        field: None,
                        message: "cannot patch non-existent item".into(),
                    })
                })?;

            if let Some(v) = patch.class {
                target.class = v;
            }
            if let Some(v) = patch.weight {
                target.weight = v;
            }
            if let Some(v) = patch.cost {
                target.cost = v;
            }
            if let Some(v) = patch.damage_small {
                target.damage_small = v;
            }
            if let Some(v) = patch.damage_large {
                target.damage_large = v;
            }
            if let Some(v) = patch.ac_bonus {
                target.ac_bonus = v;
            }
            if let Some(v) = patch.is_container {
                target.is_container = v;
            }
            if let Some(v) = patch.is_bag_of_holding {
                target.is_bag_of_holding = v;
            }
            if let Some(v) = patch.oc_magic {
                target.oc_magic = v;
            }
            if let Some(v) = patch.wand_dir {
                target.wand_dir = v;
            }
            if let Some(v) = patch.unique {
                target.unique = v;
            }
            if let Some(v) = patch.generation_weight {
                target.set_generation_weight(v);
            }
            if patch.clear_worn_property {
                target.oprop = None;
            } else if let Some(v) = patch.oprop {
                target.oprop = Some(v);
            }
            if let Some(v) = patch.oc_delay {
                target.oc_delay = v;
            }
            if let Some(v) = patch.nutrition {
                target.nutrition = v;
            }
            if let Some(v) = &patch.armor {
                target.armor = v.clone();
            }
        }
    }

    // 3. Process roles
    for patch in &pack.roles {
        let name_lower = patch.name.to_ascii_lowercase();
        let target = roles
            .iter_mut()
            .find(|r| r.name.to_ascii_lowercase() == name_lower)
            .ok_or_else(|| {
                PackError::Resolve(Diagnostic {
                    file: "roles.toml".into(),
                    entry: patch.name.clone(),
                    field: None,
                    message: "cannot patch non-existent role".into(),
                })
            })?;

        patch_role(target, patch);
    }

    let manifest = PackManifest {
        id: pack.manifest.id.clone(),
        name: pack.manifest.name.clone(),
        version: pack.manifest.version.clone(),
        base: pack.manifest.base.clone(),
        description: pack.manifest.description.clone().unwrap_or_default(),
    };

    Ok(Ruleset::from_parts(
        manifest,
        monsters,
        items,
        roles,
        base.races.clone(),
        base.mechanics.clone(),
    ))
}

/// Apply the fields a pack names to an existing species; `flags` also sets C's words.
fn patch_monster(target: &mut MonsterDef, patch: &crate::format::MonsterPatch) {
    if patch.base_hp.is_some() || patch.max_hp.is_some() {
        target.sample_hp = false;
    }
    if let Some(v) = patch.sample_hp {
        target.sample_hp = v;
    }
    if let Some(v) = patch.corpse_thaw_policy {
        target.corpse_thaw_policy = v;
    }
    if let Some(v) = patch.corpse_timeout_policy {
        target.corpse_timeout_policy = v;
    }
    if let Some(v) = patch.glyph {
        target.glyph = v;
    }
    if let Some(v) = patch.base_hp {
        target.base_hp = v;
    }
    if let Some(v) = patch.max_hp {
        target.max_hp = v;
    }
    if let Some(v) = patch.ac {
        target.ac = v;
    }
    if let Some(v) = patch.level {
        target.level = v;
    }
    if let Some(v) = patch.speed {
        target.speed = v;
    }
    if let Some(v) = patch.alignment {
        target.alignment = v;
    }
    if let Some(v) = patch.intrinsics {
        target.intrinsics = v;
    }
    if let Some(v) = &patch.attacks {
        target.attacks = v.clone();
    }
    if let Some(v) = patch.size {
        target.size = v;
    }
    if let Some(v) = patch.peaceful_by_default {
        target.peaceful_by_default = v;
    }
    if let Some(v) = patch.always_hostile {
        target.always_hostile = v;
    }
    if let Some(v) = patch.maligntyp {
        target.maligntyp = v;
    }
    if let Some(v) = patch.msound {
        target.msound = v;
    }
    patch_monster_kind(target, patch);
}

/// The second half of [`patch_monster`]: what the species is and how it is generated.
fn patch_monster_kind(target: &mut MonsterDef, patch: &crate::format::MonsterPatch) {
    if let Some(v) = patch.m2_race {
        target.m2_race = v;
    }
    if let Some(v) = patch.is_human {
        target.is_human = v;
    }
    if let Some(v) = patch.is_unique {
        target.is_unique = v;
    }
    if let Some(v) = patch.mindless {
        target.mindless = v;
    }
    if let Some(v) = patch.ai_behavior {
        target.ai_behavior = v;
    }
    if let Some(v) = &patch.abilities {
        target.abilities = v.clone();
    }
    if let Some(v) = patch.difficulty {
        target.difficulty = v;
    }
    if let Some(v) = patch.body_weight {
        target.body_weight = v;
    }
    if let Some(v) = patch.corpse_nutrition {
        target.corpse_nutrition = v;
    }
    if let Some(v) = patch.frequency {
        target.frequency = v;
    }
    if let Some(v) = &patch.gen_flags {
        target.gen_flags = v.clone();
    }
    if let Some(v) = &patch.flags {
        target.set_flags(v.clone());
    }
}

/// What a pack's `[[role]]` entry changes in the role.
fn patch_role(target: &mut RoleDef, patch: &RolePatch) {
    if let Some(v) = patch.base_hp {
        target.base_hp = v;
    }
    if let Some(v) = patch.ac {
        target.ac = v;
    }
    if let Some(v) = patch.speed {
        target.speed = v;
    }
    if let Some(v) = patch.default_alignment {
        target.default_alignment = v;
    }
    if let Some(v) = &patch.starting_items {
        target.starting_items = v.clone();
    }
    if let Some(v) = &patch.pantheon {
        target.pantheon = v.clone();
    }
    if let Some(v) = &patch.quest {
        target.quest = v.clone();
    }
    if let Some(v) = patch.initial_alignment_record {
        target.initial_alignment_record = v;
    }
    if let Some(v) = patch.spells {
        target.spells = v;
    }
}
