//! Y1: every look and every name of the generated tables has a Ukrainian
//! word, so a later extraction cannot add one unnoticed.

use nethacked_data::object_tables::JAPANESE_ITEMS;
use nethacked_data::{objclass, ObjIdx, ITEM_CATALOG};
use nethacked_i18n::objnam::look_uk;
use nethacked_i18n::{t_item, Locale};
use nethacked_types::ItemClass;

/// A magic scroll's look is its label ("ZELGO MER"): it stays as it is.
fn is_label(class: ItemClass, magic: bool) -> bool {
    class == ItemClass::Scroll && magic
}

/// The class and look of every row of C's `objects[]`, the nameless ones too
/// (the wand looks "forked", "spiked", "jeweled" of objects.h "extra
/// descriptions"), but not the scroll labels.
fn looks() -> Vec<(ItemClass, &'static str)> {
    ObjIdx::all()
        .map(objclass)
        .filter(|c| !is_label(c.class, c.magic))
        .filter_map(|c| c.descr.map(|d| (c.class, d)))
        .collect()
}

#[test]
fn every_look_has_a_ukrainian_word() {
    let all = looks();
    assert!(all.len() > 250, "{} looks", all.len());
    assert!(
        all.contains(&(ItemClass::Wand, "forked")),
        "the nameless rows"
    );
    let missing: Vec<String> = all
        .iter()
        .filter(|(class, d)| look_uk(*class, d).is_none())
        .map(|(class, d)| format!("{class:?}: {d}"))
        .collect();
    assert!(missing.is_empty(), "looks without a word: {missing:#?}");
}

#[test]
fn every_item_name_has_a_ukrainian_word() {
    let japanese = JAPANESE_ITEMS.iter().map(|(_, n)| *n);
    let missing: Vec<&str> = ITEM_CATALOG
        .iter()
        .map(|a| a.name)
        .chain(japanese)
        .filter(|n| t_item(n, Locale::Uk) == *n)
        .collect();
    assert!(missing.is_empty(), "names without a word: {missing:#?}");
}

#[test]
fn a_look_word_is_ukrainian() {
    let latin: Vec<String> = looks()
        .into_iter()
        .filter_map(|(class, d)| look_uk(class, d))
        .filter(|uk: &&str| uk.chars().any(|c| c.is_ascii_alphabetic()))
        .map(str::to_string)
        .collect();
    assert!(latin.is_empty(), "Latin letters in a look: {latin:?}");
}

/// A row no object has is a typo: the look would stay English.
#[test]
fn a_look_table_row_is_a_real_look() {
    let looks = looks();
    for dir in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/data/looks")).unwrap() {
        let path = dir.unwrap().path();
        let class = match path.file_name().unwrap().to_str().unwrap() {
            "amulet.uk.tsv" => ItemClass::Amulet,
            "armor.uk.tsv" => ItemClass::Armor,
            "gem.uk.tsv" => ItemClass::Gem,
            "potion.uk.tsv" => ItemClass::Potion,
            "ring.uk.tsv" => ItemClass::Ring,
            "scroll.uk.tsv" => ItemClass::Scroll,
            "spellbook.uk.tsv" => ItemClass::Spellbook,
            "tool.uk.tsv" => ItemClass::Tool,
            "venom.uk.tsv" => ItemClass::Venom,
            "wand.uk.tsv" => ItemClass::Wand,
            "weapon.uk.tsv" => ItemClass::Weapon,
            other => panic!("a table for no class: {other}"),
        };
        let text = std::fs::read_to_string(&path).unwrap();
        for (en, _) in text
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.split_once('\t'))
        {
            assert!(looks.contains(&(class, en)), "{path:?}: no such look {en}");
        }
    }
}

mod agreement {
    use nethacked_i18n::objnam::{
        aobjnam, obj_typename, tobjnam, xname, yobjnam2, ObjKind, ObjView, TypeView, Whose,
    };
    use nethacked_i18n::Locale::Uk;
    use nethacked_types::ItemClass as C;

    fn look(class: C, actual: &str, descr: &str, f: fn(&mut TypeView)) -> ObjView {
        let mut typ = TypeView {
            class,
            kind: ObjKind::Plain,
            actual: Some(actual.into()),
            descr: Some(descr.into()),
            name_known: false,
            ..TypeView::default()
        };
        f(&mut typ);
        ObjView {
            typ,
            dknown: true,
            ..ObjView::default()
        }
    }

    fn name(class: C, descr: &str) -> String {
        xname(&look(class, "x", descr, |_| {}), Uk)
    }

    /// The adjective takes the gender of the class word.
    #[test]
    fn the_look_agrees_with_the_class_word() {
        assert_eq!(name(C::Potion, "smoky"), "димчасте зілля");
        assert_eq!(name(C::Wand, "oak"), "дубовий жезл");
        assert_eq!(name(C::Ring, "gold"), "золота каблучка");
        assert_eq!(name(C::Amulet, "oval"), "овальний амулет");
        assert_eq!(name(C::Spellbook, "red"), "червона книга заклять");
        assert_eq!(name(C::Gem, "red"), "червоний самоцвіт");
        // the same word of C is three genders
        assert_eq!(name(C::Wand, "silver"), "срібний жезл");
        assert_eq!(name(C::Ring, "silver"), "срібна каблучка");
        assert_eq!(name(C::Spellbook, "silver"), "срібна книга заклять");
    }

    #[test]
    fn a_phrase_follows_the_class_word() {
        assert_eq!(name(C::Ring, "ruby"), "каблучка з рубіном");
        assert_eq!(
            name(C::Spellbook, "paperback"),
            "книга заклять у м'якій обкладинці"
        );
        assert_eq!(name(C::Scroll, "stamped"), "сувій зі штампом");
        assert_eq!(name(C::Scroll, "unlabeled"), "чистий сувій");
        let label = look(C::Scroll, "x", "ZELGO MER", |t| t.magic = true);
        assert_eq!(xname(&label, Uk), "сувій з написом ZELGO MER");
    }

    #[test]
    fn a_stone_and_a_gem_are_told_apart() {
        let stone = look(C::Gem, "x", "gray", |t| t.mineral = true);
        assert_eq!(xname(&stone, Uk), "сірий камінь");
    }

    #[test]
    fn a_look_without_a_class_word_is_a_whole_name() {
        assert_eq!(name(C::Armor, "buckled boots"), "чоботи з пряжками");
        assert_eq!(name(C::Weapon, "pole sickle"), "серп на древку");
        assert_eq!(name(C::Tool, "bag"), "торба");
    }

    #[test]
    fn a_known_type_keeps_its_look_in_brackets() {
        let o = look(C::Potion, "healing", "bubbly", |t| t.name_known = true);
        assert_eq!(
            obj_typename(&o.typ, false, Uk),
            "зілля зцілення (булькаюче)"
        );
        let ring = look(C::Ring, "x", "ruby", |_| {});
        assert_eq!(obj_typename(&ring.typ, false, Uk), "каблучка (з рубіном)");
    }

    /// C's `otense` is English: the verb of a Ukrainian line is the caller's
    /// own word, and the form puts it after the name as it is, whole.
    #[test]
    fn a_ukrainian_verb_is_kept_as_given() {
        let o = look(C::Potion, "x", "smoky", |_| {});
        let whose = Whose::default();
        assert_eq!(
            aobjnam(&o, whose, Some("світиться"), Uk),
            "димчасте зілля світиться"
        );
        assert_eq!(
            yobjnam2(&o, whose, Some("падає"), Uk),
            "Димчасте зілля падає"
        );
        assert_eq!(
            tobjnam(&o, whose, Some("відлітає"), Uk),
            "Димчасте зілля відлітає"
        );
        assert_eq!(aobjnam(&o, whose, None, Uk), "димчасте зілля");
    }
}
