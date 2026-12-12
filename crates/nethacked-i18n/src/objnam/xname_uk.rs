//! The Ukrainian `xname` and type names: built from the same view as C's.
//! A known type has one whole word or phrase in `t_item`; a look has its
//! word in `looks`, in the gender of the class word.

use nethacked_types::generated::grammar::TINTXTS;
use nethacked_types::{ItemClass, Locale};

use super::looks::{look_text_uk, with_class_word};
use super::texts::gameover_text;
use super::view::{ObjKind, ObjView, TypeView};
use super::xname::{holiness, obj_is_pname, tin_variety, type_names};
use crate::{t_item, t_monster};

const UK: Locale = Locale::Uk;

pub(super) fn xname_uk(o: &ObjView) -> String {
    let oname = o.oname.as_deref().unwrap_or_default();
    if obj_is_pname(o) {
        return t_item(oname, UK);
    }
    let name = state_uk(o, base_uk(o)) + &gameover_text(o, UK);
    if o.oname.is_none() || !o.is_dknown() {
        return name;
    }
    format!("{name} на ім'я {}", t_item(oname, UK))
}

/// The class's word: what an object is before anything is known of it.
fn class_word_uk(t: &TypeView) -> Option<&'static str> {
    Some(match t.class {
        _ if t.kind == ObjKind::Whole => return None,
        _ if t.kind == ObjKind::Novel => "книга",
        ItemClass::Amulet => "амулет",
        ItemClass::Potion => "зілля",
        ItemClass::Scroll => "сувій",
        ItemClass::Wand => "жезл",
        ItemClass::Ring => "каблучка",
        ItemClass::Spellbook => "книга заклять",
        ItemClass::Gem if t.mineral => "камінь",
        ItemClass::Gem => "самоцвіт",
        _ => return None,
    })
}

/// The type's whole English name, the key of `t_item`: "potion of healing".
fn full_name(t: &TypeView, actual: &str) -> String {
    let word = match t.class {
        _ if matches!(
            t.kind,
            ObjKind::Whole | ObjKind::Novel | ObjKind::BookOfTheDead
        ) =>
        {
            return actual.to_string()
        }
        ItemClass::Potion => "potion",
        ItemClass::Scroll => "scroll",
        ItemClass::Wand => "wand",
        ItemClass::Ring => "ring",
        ItemClass::Spellbook => "spellbook",
        _ => return actual.to_string(),
    };
    format!("{word} of {actual}")
}

/// The name, the hero's name or the look, by what the hero knows.
fn base_uk(o: &ObjView) -> String {
    let t = &o.typ;
    let (actual, descr) = type_names(t, o.samurai);
    let dn = descr.unwrap_or(actual);
    let yendor = matches!(
        t.kind,
        ObjKind::AmuletOfYendor | ObjKind::FakeAmuletOfYendor
    );
    // food, coins, rocks, balls, chains and dragon scales have no look
    let always = matches!(
        t.class,
        ItemClass::Food | ItemClass::Coin | ItemClass::Chain | ItemClass::Rock | ItemClass::Ball
    ) || t.kind == ObjKind::DragonScales;
    let shield = matches!(t.kind, ObjKind::RacialShield | ObjKind::ShieldOfReflection);
    let seen = o.is_dknown() || (t.class == ItemClass::Armor && !shield);
    if always {
        return t_item(actual, UK);
    }
    if !seen {
        return match class_word_uk(t) {
            Some(word) => word.to_string(),
            None if shield => t_item("shield", UK),
            None => look_name(t, dn, descr.is_some()),
        };
    }
    if yendor {
        return t_item(if o.is_known() { actual } else { dn }, UK);
    }
    if o.nn() {
        return match holiness(o) {
            "" => t_item(&full_name(t, actual), UK),
            holy => t_item(&format!("potion of {holy}{actual}"), UK),
        };
    }
    let word = class_word_uk(t);
    if let Some(un) = t.uname.as_deref() {
        let word = word.map_or_else(|| look_name(t, dn, descr.is_some()), str::to_string);
        return format!("{word} під назвою {un}");
    }
    match word {
        Some(word) if t.class == ItemClass::Scroll && t.magic => {
            format!("{word} з написом {dn}")
        }
        Some(word) => with_class_word(t.class, word, dn),
        None => look_name(t, dn, descr.is_some()),
    }
}

/// A name with no class word: the look's whole name, or the type's own.
fn look_name(t: &TypeView, dn: &str, is_look: bool) -> String {
    match is_look {
        true => look_text_uk(t.class, dn),
        false => t_item(dn, UK),
    }
}

/// The name with what C puts around it: the monster, a tin's contents, a
/// glob's size and the marks of `xname_flags`.
fn state_uk(o: &ObjView, name: String) -> String {
    let monster = o.monster.as_ref().map(|m| t_monster(&m.name, UK));
    match (o.typ.kind, monster) {
        (ObjKind::Tin, monster) if o.is_known() => tin_uk(o, &name, monster),
        (ObjKind::Statue, Some(m)) if o.historic => format!("історична {name} ({m})"),
        (ObjKind::Statue | ObjKind::Figurine, Some(m)) => format!("{name} ({m})"),
        (ObjKind::Glob, _) => {
            let size = match o.owt {
                0..=100 => "мала",
                101..=300 => "середня",
                301..=500 => "велика",
                _ => "величезна",
            };
            format!("{name} ({size})")
        }
        (ObjKind::Towel, _) if o.spe > 0 => format!("{name} (вологий)"),
        _ if o.poisoned => format!("{name} (отруєно)"),
        _ if o.diluted && o.is_dknown() => format!("{name} (розбавлене)"),
        _ if o.typ.class == ItemClass::Ball && o.owt > o.oc_weight => {
            format!("{name} (дуже важке)")
        }
        _ => name,
    }
}

fn tin_uk(o: &ObjView, name: &str, monster: Option<String>) -> String {
    if o.spe == 1 {
        return format!("{name} (шпинат)");
    }
    let Some(monster) = monster else {
        return format!("{name} (порожня)");
    };
    let variety = tin_variety(o).filter(|_| (o.cknown || o.override_id) && o.spe < 0);
    match variety.and_then(|r| TINTXTS.get(r)) {
        Some(t) => format!("{name} ({monster}; {})", variety_uk(t.txt)),
        None => format!("{name} ({monster})"),
    }
}

/// C's `tintxts[]` words in Ukrainian.
fn variety_uk(txt: &str) -> &str {
    match txt {
        "rotten" => "зіпсоване",
        "homemade" => "домашнє",
        "soup made from" => "суп",
        "french fried" => "фрі",
        "pickled" => "мариноване",
        "boiled" => "варене",
        "smoked" => "копчене",
        "dried" => "сушене",
        "deep fried" => "у фритюрі",
        "szechuan" => "по-сичуанськи",
        "broiled" => "на грилі",
        "stir fried" => "смажене",
        "sauteed" => "соте",
        "candied" => "зацукроване",
        "pureed" => "пюре",
        other => other,
    }
}

/// C `obj_typename` in Ukrainian.
pub(super) fn obj_typename_uk(t: &TypeView, samurai: bool) -> String {
    let (actual, descr) = type_names(t, samurai);
    let word = class_word_uk(t).map(str::to_string);
    let name = if t.name_known {
        t_item(&full_name(t, actual), UK)
    } else {
        word.clone()
            .unwrap_or_else(|| look_name(t, descr.unwrap_or(actual), descr.is_some()))
    };
    let called = match t.uname.as_deref() {
        Some(un) => format!("{name} під назвою {un}"),
        None => name,
    };
    match descr {
        Some(dn) if t.name_known || word.is_some() => {
            format!("{called} ({})", look_text_uk(t.class, dn))
        }
        _ => called,
    }
}
