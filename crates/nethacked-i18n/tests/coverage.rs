use nethacked_i18n::monnam::{mon_nam, MonsterView};
use nethacked_i18n::{
    t, t_item, t_monster, Messages, ALL_KEYS, UK_IDENTICAL_KEYS, UK_IDENTICAL_NAMES,
};
use nethacked_types::Locale;

#[test]
fn every_bestiary_name_is_translated() {
    let missing: Vec<_> = nethacked_data::BESTIARY
        .iter()
        .map(|m| m.name)
        .filter(|n| !UK_IDENTICAL_NAMES.contains(&n.to_lowercase().as_str()))
        .filter(|n| t_monster(n, Locale::Uk) == *n)
        .collect();
    assert!(missing.is_empty(), "untranslated monsters: {missing:?}");
}

/// The names a corpse, statue or figurine has by the monster's gender (C
/// `mons[].pmnames[]`).
#[test]
fn every_gendered_monster_name_is_translated() {
    let missing: Vec<_> = nethacked_data::PMNAMES
        .iter()
        .flatten()
        .flatten()
        .filter(|n| !UK_IDENTICAL_NAMES.contains(&n.to_lowercase().as_str()))
        .filter(|n| t_monster(n, Locale::Uk) == **n)
        .collect();
    assert!(missing.is_empty(), "untranslated monsters: {missing:?}");
}

#[test]
fn every_catalog_item_is_translated() {
    let missing: Vec<_> = nethacked_data::ITEM_CATALOG
        .iter()
        .map(|i| i.name)
        .filter(|n| !UK_IDENTICAL_NAMES.contains(&n.to_lowercase().as_str()))
        .filter(|n| t_item(n, Locale::Uk) == *n)
        .collect();
    assert!(missing.is_empty(), "untranslated items: {missing:?}");
}

#[test]
fn every_key_differs_between_locales() {
    let same: Vec<_> = ALL_KEYS
        .iter()
        .filter(|k| !UK_IDENTICAL_KEYS.contains(k))
        .filter(|k| t(k, Locale::En) == t(k, Locale::Uk))
        .collect();
    assert!(same.is_empty(), "keys not translated: {same:?}");
}

#[test]
fn messages_translate_embedded_names() {
    let s = Messages::attack_hit("Hero", "jackal", 3, Locale::Uk);
    assert!(!s.contains("jackal"), "{s}");
    assert!(s.contains(&t_monster("jackal", Locale::Uk)));
    assert_ne!(
        t_item(
            "cheap plastic imitation of the Amulet of Yendor",
            Locale::Uk
        ),
        "cheap plastic imitation of the Amulet of Yendor"
    );
}

#[test]
fn corpse_suffix_is_case_insensitive() {
    assert_ne!(t_item("Jackal Corpse", Locale::Uk), "Jackal Corpse");
}

#[test]
fn cmd_bar_fits_and_mentions_esc() {
    for loc in [Locale::En, Locale::Uk] {
        let s = t("tui.cmd_bar", loc);
        assert!(
            s.chars().count() <= 80,
            "{loc:?}: {} chars",
            s.chars().count()
        );
        assert!(s.contains("Esc"), "{loc:?}: {s}");
    }
}

/// C `mon_nam` of a monster in sight.
fn named(name: &str, locale: Locale) -> String {
    let view = MonsterView {
        name: name.into(),
        spotted: true,
        ..MonsterView::default()
    };
    mon_nam(&view, locale)
}

#[test]
fn peace_messages_are_translated() {
    assert_eq!(
        Messages::gets_angry(&named("watchman", Locale::En), Locale::En),
        "The watchman gets angry!"
    );
    assert_eq!(
        Messages::gets_angry("Medusa", Locale::En),
        "Medusa gets angry!"
    );
    let uk = Messages::gets_angry(&named("watchman", Locale::Uk), Locale::Uk);
    assert!(!uk.contains("watchman"), "{uk}");
    for (en, uk) in [
        (
            Messages::sanctum_infidel(Locale::En).to_string(),
            Messages::sanctum_infidel(Locale::Uk).to_string(),
        ),
        (
            Messages::sanctum_be_gone(Locale::En).to_string(),
            Messages::sanctum_be_gone(Locale::Uk).to_string(),
        ),
        (
            Messages::feel_hypocrite(Locale::En).to_string(),
            Messages::feel_hypocrite(Locale::Uk).to_string(),
        ),
        (
            Messages::engraving_fades(Locale::En).to_string(),
            Messages::engraving_fades(Locale::Uk).to_string(),
        ),
        (
            Messages::peaceful_in_the_way(&named("gnome", Locale::En), Locale::En),
            Messages::peaceful_in_the_way(&named("gnome", Locale::Uk), Locale::Uk),
        ),
        (
            Messages::peaceful_wont_swap(&named("priest", Locale::En), Locale::En),
            Messages::peaceful_wont_swap(&named("priest", Locale::Uk), Locale::Uk),
        ),
        (
            Messages::swap_places_with(&named("gnome", Locale::En), Locale::En),
            Messages::swap_places_with(&named("gnome", Locale::Uk), Locale::Uk),
        ),
        (
            Messages::guardians_angry_too("warrior", true, Locale::En),
            Messages::guardians_angry_too("warrior", true, Locale::Uk),
        ),
    ] {
        assert_ne!(en, uk);
        assert!(
            !uk.contains("gnome") && !uk.contains("priest") && !uk.contains("warrior"),
            "{uk}"
        );
    }
    assert_eq!(
        Messages::guardians_angry_too("warrior", true, Locale::En),
        "The warriors appear to be angry too..."
    );
}

#[test]
fn more_label_is_8_columns_in_both_locales() {
    // topl.c:264 keeps 8 columns free for --More-- (wintty.c defmorestr).
    assert_eq!(Messages::more_label(Locale::En), "--More--");
    assert_eq!(Messages::more_label(Locale::Uk), "--Далі--");
    for loc in [Locale::En, Locale::Uk] {
        assert_eq!(Messages::more_label(loc).chars().count(), 8, "{loc:?}");
    }
}

#[test]
fn door_open_and_close_messages_match_lock_c() {
    // lock.c:906 pline_The("door opens."); lock.c:1040 pline_The("door closes.").
    assert_eq!(Messages::door_opens(Locale::En), "The door opens.");
    assert_eq!(Messages::door_closes(Locale::En), "The door closes.");
    assert_eq!(Messages::door_opens(Locale::Uk), "Двері відчиняються.");
    assert_eq!(Messages::door_closes(Locale::Uk), "Двері зачиняються.");
}

#[test]
fn command_api_texts_follow_c_and_are_translated() {
    let en = Locale::En;
    // invent.c getobj; decl.c:43, :48; cmd.c getdir.
    assert_eq!(
        Messages::getobj_prompt("zap", "a-f", en),
        "What do you want to zap? [a-f or ?*]"
    );
    assert_eq!(
        Messages::getobj_prompt("zap", "", en),
        "What do you want to zap? [*]"
    );
    assert_eq!(
        Messages::nothing_to("zap", en),
        "You don't have anything to zap."
    );
    assert_eq!(
        Messages::silly_thing("zap", en),
        "That is a silly thing to zap."
    );
    let pairs = |f: fn(Locale) -> String| (f(en), f(Locale::Uk));
    let all = [
        pairs(|l| Messages::getobj_prompt("zap", "c", l)),
        pairs(|l| Messages::nothing_to("zap", l)),
        pairs(|l| Messages::silly_thing("zap", l)),
        pairs(|l| Messages::no_such_object(l).into()),
        pairs(|l| Messages::never_mind(l).into()),
        pairs(|l| Messages::in_what_direction(l).into()),
        pairs(|l| Messages::not_implemented(l).into()),
        pairs(|l| Messages::being_worn(l).into()),
        pairs(|l| Messages::unpaid_cost(10, l)),
        pairs(|l| Messages::you_kill(true, &named("little dog", l), l)),
        pairs(|l| Messages::is_killed(false, &named("little dog", l), l)),
        pairs(|l| Messages::is_killed(true, "", l)),
        pairs(|l| Messages::sad_feeling(l).into()),
    ];
    for (en_text, uk_text) in all {
        assert_ne!(en_text, uk_text);
        assert!(!uk_text.contains("zap"), "{uk_text}");
    }
}

/// The lines of monsters' attacks: the name and the rest in one language.
#[test]
fn attack_lines_are_translated_whole() {
    let pairs = |f: fn(Locale) -> String| (f(Locale::En), f(Locale::Uk));
    for (en, uk) in [
        pairs(|l| Messages::put_to_sleep_by(&named("homunculus", l), l)),
        pairs(|l| Messages::fever_and_chills_from(&named("sewer rat", l), l)),
        pairs(|l| Messages::you_stick_to(&named("lichen", l), l)),
        pairs(|l| Messages::coils_around_you(&named("python", l), l)),
        pairs(|l| Messages::turns_you_to_stone("", l)),
        pairs(|l| Messages::feverish_from_bite(&named("jackal", l), l)),
        pairs(|l| Messages::chuckles(&named("gremlin", l), l)),
        pairs(|l| Messages::reaches_out_with_fever("", l)),
        pairs(|l| Messages::blinds_you(&named("raven", l), l)),
        pairs(|l| Messages::steals_gold(&named("leprechaun", l), 5, l)),
        pairs(|l| Messages::steals_the_amulet("", l)),
        pairs(|l| Messages::vanishes(&named("water nymph", l), l)),
        pairs(|l| Messages::frozen_by(Some(&named("ghoul", l)), l)),
        pairs(|l| Messages::nurse_hits(&named("nurse", l), l)),
    ] {
        assert!(en.is_ascii(), "{en}");
        assert!(!uk.contains(|c: char| c.is_ascii_alphabetic()), "{uk}");
    }
}
