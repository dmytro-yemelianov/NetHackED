use crate::roles::RoleId;
use nethacked_types::{Alignment, Deity, Pantheon};

#[rustfmt::skip]
#[path = "generated/pantheons.rs"]
mod gods;
use gods::{god_names, goddesses};

/// Returns the 3-deity pantheon (Lawful, Neutral, Chaotic) for a character role.
// not modelled: role_init's draw of another role's gods for a Priest, who has none (M8); until
// then each of hers is Moloch, the name the engine has for want of one
pub fn get_pantheon_for_role(role: RoleId) -> Pantheon {
    let [lawful, neutral, chaotic] = god_names(role).unwrap_or(["Moloch"; 3]);
    let deity = |name: &str, align| Deity {
        name: name.into(),
        align,
    };
    Pantheon {
        lawful: deity(lawful, Alignment::Lawful),
        neutral: deity(neutral, Alignment::Neutral),
        chaotic: deity(chaotic, Alignment::Chaotic),
    }
}

/// C `align_gtitle(alignment)`: "god", or "goddess" when the role's god of `align` is one.
// typed: C's own words for the quest texts' `%G`
// C: pray.c align_gtitle
pub fn align_gtitle(role: RoleId, align: Option<Alignment>) -> &'static str {
    let [lawful, neutral, chaotic] = goddesses(role);
    let goddess = match align {
        Some(Alignment::Lawful) => lawful,
        Some(Alignment::Neutral) => neutral,
        Some(Alignment::Chaotic) => chaotic,
        Some(Alignment::Unaligned) | None => false,
    };
    match goddess {
        true => "goddess",
        false => "god",
    }
}

/// Returns the primary patron deity for a role given their personal alignment.
pub fn get_patron_deity(role: RoleId, align: Alignment) -> Deity {
    let p = get_pantheon_for_role(role);
    match align {
        Alignment::Lawful => p.lawful,
        Alignment::Neutral => p.neutral,
        Alignment::Chaotic => p.chaotic,
        Alignment::Unaligned => p.neutral,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (role, lawful, neutral, chaotic) from NetHack C `role.c` urole[] god fields.
    const C_PANTHEONS: [(RoleId, &str, &str, &str); 9] = [
        (
            RoleId::Archaeologist,
            "Quetzalcoatl",
            "Camaxtli",
            "Huhetotl",
        ),
        (RoleId::Barbarian, "Mitra", "Crom", "Set"),
        (RoleId::Healer, "Athena", "Hermes", "Poseidon"),
        (RoleId::Knight, "Lugh", "Brigit", "Manannan Mac Lir"),
        (RoleId::Monk, "Shan Lai Ching", "Chih Sung-tzu", "Huan Ti"),
        (RoleId::Rogue, "Issek", "Mog", "Kos"),
        (RoleId::Tourist, "Blind Io", "The Lady", "Offler"),
        (RoleId::Valkyrie, "Tyr", "Odin", "Loki"),
        (RoleId::Wizard, "Ptah", "Thoth", "Anhur"),
    ];

    #[test]
    fn pantheons_match_role_c() {
        for (r, l, n, c) in C_PANTHEONS {
            let p = get_pantheon_for_role(r);
            assert_eq!(p.lawful.name, l, "{r:?} lawful");
            assert_eq!(p.neutral.name, n, "{r:?} neutral");
            assert_eq!(p.chaotic.name, c, "{r:?} chaotic");
            assert_eq!(get_patron_deity(r, Alignment::Chaotic).name, c);
        }
    }

    #[test]
    fn test_all_roles_have_valid_pantheons() {
        let roles = [
            RoleId::Valkyrie,
            RoleId::Wizard,
            RoleId::Barbarian,
            RoleId::Rogue,
            RoleId::Knight,
            RoleId::Monk,
            RoleId::Healer,
            RoleId::Tourist,
            RoleId::Archaeologist,
        ];

        for r in roles {
            let p = get_pantheon_for_role(r);
            assert_eq!(p.lawful.align, Alignment::Lawful);
            assert_eq!(p.neutral.align, Alignment::Neutral);
            assert_eq!(p.chaotic.align, Alignment::Chaotic);
            assert!(!p.lawful.name.is_empty());
            assert!(!p.neutral.name.is_empty());
            assert!(!p.chaotic.name.is_empty());
        }
    }
}
