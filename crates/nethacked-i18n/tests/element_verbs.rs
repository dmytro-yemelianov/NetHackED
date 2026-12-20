//! M5b S8: the verbs and count words of the lines of erosion and destruction,
//! in both languages (trap.c:253, :375, :4643; uhitm.c:3642; zap.c:5903-5911).

use nethacked_i18n::{Erosion, Holder, Messages};
use nethacked_types::Locale::{En, Uk};

#[test]
fn the_verbs_come_localized() {
    assert_eq!(Messages::verb_are(En), "are");
    assert_eq!(Messages::verb_seem(En), "seem");
    assert_eq!(Messages::verb_fade(true, En), "fade");
    assert_eq!(Messages::verb_fade(false, Uk), "вицвітає");
    assert_eq!(Messages::verb_fade(true, Uk), "вицвітають");
    for v in [Messages::verb_are(Uk), Messages::verb_seem(Uk)] {
        assert!(!v.is_ascii());
    }
}

#[test]
fn the_ukrainian_lines_with_a_verb_read_whole() {
    let are = format!("Ваш плащ {}", Messages::verb_are(Uk));
    assert_eq!(
        Messages::grease_protects(&are, Uk),
        "Ваш плащ захищено шаром мастила!"
    );
    let seem = format!("Ваш перстень {}", Messages::verb_seem(Uk));
    assert_eq!(
        Messages::seems_less_effective(&seem, Uk),
        "Ваш перстень ніби ослаблено."
    );
    let fade = format!("ваш сувій {}", Messages::verb_fade(false, Uk));
    assert_eq!(
        Messages::scroll_fades(Holder::Nobody, &fade, Uk),
        "Ваш сувій вицвітає."
    );
    assert_eq!(
        Messages::grease_protects("Your cloak are", En),
        "Your cloak are protected by the layer of grease!"
    );
}

#[test]
fn the_not_affected_line_names_its_cause() {
    let words = [
        (Erosion::Burn, "heat", "нагрівання"),
        (Erosion::Rust, "oxidation", "окиснення"),
        (Erosion::Rot, "decay", "гниття"),
        (Erosion::Corrode, "corrosion", "роз'їдання"),
    ];
    for (e, en, uk) in words {
        assert_eq!(
            Messages::not_affected_by(Holder::You, "cloak", e, En),
            format!("Your cloak is not affected by {en}.")
        );
        assert_eq!(
            Messages::not_affected_by(Holder::You, "плащ", e, Uk),
            format!("Ваш плащ не зазнає шкоди від {uk}.")
        );
    }
}

#[test]
fn the_destroyed_line_counts_in_both_languages() {
    let cases = [
        (1, 1, "", ""),
        (1, 3, "One of ", ": один із них "),
        (2, 3, "Some of ", ": деякі з них "),
        (2, 2, "Both of ", ": обидва "),
        (3, 3, "All of ", ": усі "),
    ];
    for (cnt, quan, en, uk) in cases {
        let line = Messages::items_destroyed(cnt, quan, "your potions", 1, "boil and explode", En);
        assert_eq!(line, format!("{en}your potions boil and explode!"));
        let how = if cnt > 1 {
            "закипають і вибухають"
        } else {
            "закипає й вибухає"
        };
        let name = if uk.is_empty() {
            "ваше зілля "
        } else {
            "ваші зілля"
        };
        let line = Messages::items_destroyed(cnt, quan, name.trim_end(), 1, "", Uk);
        let sep = if uk.is_empty() { " " } else { "" };
        assert_eq!(line, format!("{}{sep}{uk}{how}!", name.trim_end()));
    }
}
