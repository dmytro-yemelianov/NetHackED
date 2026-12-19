//! The first and last entry of each attack table, against C (mcastu.h/c, minion.c, wizard.c, mthrowu.c, zap.c, explode.c).
use nethacked_data::attack_tables::*;
use nethacked_data::symbols::cmap;
use nethacked_data::MonsterSpeciesId as M;

#[test]
fn spell_tables_match_mcastu() {
    assert_eq!(MCAST_DATA.len(), 20);
    // MONSPELL(PSI_BOLT, 0, MCF_HOSTILE|MCF_SIGHT) and MONSPELL(DEATH_TOUCH, 20, MCF_HOSTILE|MCF_SIGHT)
    assert_eq!(
        (MCAST_DATA[0].level, MCAST_DATA[0].flags),
        (0, MCF_HOSTILE | MCF_SIGHT)
    );
    assert_eq!(
        (
            MCAST_DATA[MCAST_DEATH_TOUCH].level,
            MCAST_DATA[MCAST_DEATH_TOUCH].flags
        ),
        (20, 6)
    );
    assert_eq!(MCAST_DATA[MCAST_CURE_SELF].flags, MCF_INDIRECT);
    assert_eq!(
        (MCF_NONE, MCF_INDIRECT, MCF_SIGHT, MCF_HOSTILE),
        (0, 1, 2, 4)
    );
    assert_eq!(
        (MON_CLERIC_SPELLS[0], MON_CLERIC_SPELLS[9]),
        (MCAST_OPEN_WOUNDS, MCAST_GEYSER)
    );
    assert_eq!(MON_CLERIC_SPELLS.len(), 10);
    assert_eq!(
        (MON_WIZARD_SPELLS[0], MON_WIZARD_SPELLS[11]),
        (MCAST_PSI_BOLT, MCAST_DEATH_TOUCH)
    );
    assert_eq!(MON_WIZARD_SPELLS.len(), 12);
}

#[test]
fn word_tables_match_c() {
    assert_eq!(
        ELEMENTALS,
        [
            M::AIR_ELEMENTAL,
            M::FIRE_ELEMENTAL,
            M::EARTH_ELEMENTAL,
            M::WATER_ELEMENTAL
        ]
    );
    assert_eq!(
        (RANDOM_INSULT[0], RANDOM_INSULT[RANDOM_INSULT.len() - 1]),
        ("antic", "wretch")
    );
    assert_eq!(RANDOM_INSULT[24], "villein");
    assert_eq!(RANDOM_MALEDICTION[0], "Hell shall soon claim thy remains,");
    assert_eq!(
        RANDOM_MALEDICTION[RANDOM_MALEDICTION.len() - 1],
        "Verily, thou shalt be one dead"
    );
    assert_eq!(
        (HALLUBLASTS[0], HALLUBLASTS[HALLUBLASTS.len() - 1]),
        ("asteroids", "zorkmids")
    );
    assert_eq!(
        (
            FLASH_TYPES.len(),
            FLASH_TYPES[0],
            FLASH_TYPES[11],
            FLASH_TYPES[27],
            FLASH_TYPES[29]
        ),
        (30, "magic missile", "fireball", "blast of acid", "")
    );
}

#[test]
fn zap_and_explosion_tables_match_c() {
    assert_eq!(DESTROY_STRINGS.len(), 7);
    assert_eq!(
        DESTROY_STRINGS[0],
        [
            "freezes and shatters",
            "freeze and shatter",
            "shattered potion"
        ]
    );
    assert_eq!(
        DESTROY_STRINGS[6],
        ["breaks apart and explodes", "", "exploding wand"]
    );
    assert_eq!(
        EXPLOSION[0],
        [cmap::S_expl_tl, cmap::S_expl_ml, cmap::S_expl_bl]
    );
    assert_eq!(
        EXPLOSION[2],
        [cmap::S_expl_tr, cmap::S_expl_mr, cmap::S_expl_br]
    );
    assert_eq!(
        (ZT_MAGIC_MISSILE, ZT_FIRE, ZT_DEATH, ZT_POISON_GAS, ZT_ACID),
        (0, 1, 4, 6, 7)
    );
    assert_eq!((EXPL_DARK, EXPL_FIERY, EXPL_FROSTY, EXPL_MAX), (0, 5, 6, 7));
    assert_eq!(MAX_NUM_WORMS, 32);
}

#[test]
fn zaptype_folds_monster_values() {
    // zap.c zaptype: -39..-30 is a monster's wand (to 0..9); other negatives are the hero's by abs()
    assert_eq!(
        (
            zaptype(-30),
            zaptype(-39),
            zaptype(-12),
            zaptype(-24),
            zaptype(5)
        ),
        (0, 9, 12, 24, 5)
    );
    assert!(is_hero_spell(10) && is_hero_spell(19) && !is_hero_spell(20));
}
